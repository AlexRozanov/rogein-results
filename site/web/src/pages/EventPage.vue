<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";
import { useRoute, useRouter } from "vue-router";
import { sportKindLabel } from "../content/site";
import { protocolDescription, settlePageTitle, startTabTitle } from "../pageTitle";
import { isPublishedGone, replaceWithPublished } from "../liveToPublished";
import PageLoading from "../components/PageLoading.vue";
import StartGallery, { type StartPhoto } from "../components/StartGallery.vue";
import {
  buildSplitCells,
  inferCourseCps,
  splitColumns,
  type SplitCell,
  type SplitCol,
} from "../orientSplits";

type SourceId = number | string;

type AwardGroup = {
  id: number;
  source_id: number;
  name: string;
  course_cps?: number[] | null;
  course_random_order?: Array<number | boolean> | null;
};

type ResultRow = {
  award_group_id: number;
  participant_source_id: SourceId;
  bib: string;
  name: string;
  gender: string | null;
  age: number | null;
  team_id: number | null;
  format_name: string | null;
  place: number | null;
  points_raw: number;
  penalty_points: number;
  points_final: number;
  elapsed_seconds: number;
  penalty_minutes?: number;
  result_seconds?: number | null;
  status: string;
  marks?: unknown;
};

type TeamPos = "none" | "start" | "mid" | "end" | "only";

const OVERALL_GROUP_ID = 0;
const OVERALL_GROUP_NAME = "Общий протокол";

type ResultBlock = {
  group: AwardGroup;
  rows: ResultRow[];
  leaderElapsed: number | null;
  splitCols: SplitCol[];
  splitCells: Array<Array<SplitCell | null>>;
  showFormat?: boolean;
};

type EventDetail = {
  slug: string;
  title: string;
  competition_date: string | null;
  sport_kind?: string;
  map_url: string | null;
  start_cp?: number | null;
  finish_cp?: number | null;
  revision?: number;
  published_at?: string;
  award_groups: AwardGroup[];
  results: ResultRow[];
  photos?: StartPhoto[];
};

const route = useRoute();
const router = useRouter();
const isLive = computed(() => route.path.startsWith("/live/"));
const event = ref<EventDetail | null>(null);
const error = ref("");
const loading = ref(true);
watch([event, error, loading], () => {
  if (loading.value && !event.value) return;
  if (event.value) {
    settlePageTitle(
      startTabTitle(event.value.title, event.value.competition_date, event.value.sport_kind),
      protocolDescription(
        event.value.title,
        event.value.competition_date,
        event.value.results?.length ?? 0,
        event.value.sport_kind,
      ),
    );
    return;
  }
  if (!loading.value) settlePageTitle("СК Малахит");
});
const updatedAt = ref<Date | null>(null);
const liveConnected = ref(false);
const showSplits = ref(false);
const compareIds = ref<Record<number, string[]>>({});
const compareQuery = ref<Record<number, string>>({});
const compareMenuFor = ref<number | null>(null);
const activeGroupId = ref<number | null>(null);
const navOpen = ref(false);
const navRef = ref<HTMLElement | null>(null);
const navBarRef = ref<HTMLElement | null>(null);
let observer: IntersectionObserver | null = null;
let navResizeObserver: ResizeObserver | null = null;
let liveSource: EventSource | null = null;
let livePoll: number | null = null;

const awaitingResults = computed(
  () => isLive.value && !!event.value && event.value.results.length === 0,
);
const awaitingResultsText = computed(() => {
  const title = event.value?.title.trim() || "старта";
  const date = formatRuDate(event.value?.competition_date);
  return date
    ? `Результаты «${title}» появятся на этой странице ${date}.`
    : `Результаты «${title}» появятся на этой странице.`;
});
const isOrient = computed(() => event.value?.sport_kind !== "rogaine");
const groupNavLabel = computed(() => (isOrient.value ? "Дистанции" : "Наградные группы"));
const groupNavAllLabel = computed(() => (isOrient.value ? "Все дистанции" : "Все группы"));
const emptyGroupText = computed(() =>
  isOrient.value ? "На этой дистанции пока нет результатов" : "В этой группе пока нет результатов",
);
const groupedResults = computed((): ResultBlock[] => {
  if (!event.value) return [];
  const startCp = event.value.start_cp ?? 241;
  const finishCp = event.value.finish_cp ?? 240;
  const blocks = event.value.award_groups.map((group) => {
    const rows = sortRogaineRows(
      event.value!.results.filter((row) => row.award_group_id === group.id),
      isOrient.value,
    );
    const okTimes = rows
      .filter((row) => isOk(row.status) && row.elapsed_seconds > 0)
      .map((row) => row.elapsed_seconds);
    const leaderElapsed = okTimes.length ? Math.min(...okTimes) : null;
    const course = inferCourseCps(group.course_cps, rows, startCp, finishCp);
    const cols: SplitCol[] = splitColumns(course, finishCp, group.course_random_order ?? []);
    const splitCells: Array<Array<SplitCell | null>> = cols.length
      ? buildSplitCells(rows, cols, startCp)
      : rows.map(() => []);
    return { group, rows, leaderElapsed, splitCols: cols, splitCells, showFormat: false };
  });
  if (!isOrient.value) {
    const rows = rankOverallRows(uniqueOverallRows(event.value.results));
    blocks.push({
      group: {
        id: OVERALL_GROUP_ID,
        source_id: OVERALL_GROUP_ID,
        name: OVERALL_GROUP_NAME,
      },
      rows,
      leaderElapsed: null,
      splitCols: [],
      splitCells: rows.map(() => []),
      showFormat: true,
    });
  }
  return blocks;
});

const navGroups = computed(() => {
  const groups = event.value?.award_groups ?? [];
  if (isOrient.value || !event.value) return groups;
  return [
    ...groups,
    { id: OVERALL_GROUP_ID, source_id: OVERALL_GROUP_ID, name: OVERALL_GROUP_NAME },
  ];
});

const displayedResults = computed(() => {
  const startCp = event.value?.start_cp ?? 241;
  return groupedResults.value.map((block) => {
    const selected = compareIds.value[block.group.id] ?? [];
    const comparing = isOrient.value && selected.length >= 2;
    if (!comparing) {
      return {
        ...block,
        viewRows: block.rows,
        viewSplitCells: block.splitCells,
        viewLeader: block.leaderElapsed,
        comparing: false,
        selected,
      };
    }
    const idSet = new Set(selected);
    const viewRows = block.rows.filter((row) => idSet.has(sourceKey(row.participant_source_id)));
    const viewSplitCells = block.splitCols.length
      ? buildSplitCells(viewRows, block.splitCols, startCp)
      : viewRows.map(() => []);
    const okTimes = viewRows
      .filter((row) => isOk(row.status) && row.elapsed_seconds > 0)
      .map((row) => row.elapsed_seconds);
    return {
      ...block,
      viewRows,
      viewSplitCells,
      viewLeader: okTimes.length ? Math.min(...okTimes) : null,
      comparing: true,
      selected,
    };
  });
});

function normName(value: string) {
  return value.trim().toLowerCase().replace(/ё/g, "е");
}

function selectedRows(block: { group: AwardGroup; rows: ResultRow[] }) {
  const ids = compareIds.value[block.group.id] ?? [];
  return ids
    .map((id) => block.rows.find((row) => sourceKey(row.participant_source_id) === id))
    .filter((row): row is ResultRow => Boolean(row));
}

function compareSuggestions(block: { group: AwardGroup; rows: ResultRow[] }) {
  const q = normName(compareQuery.value[block.group.id] ?? "");
  const selected = new Set(compareIds.value[block.group.id] ?? []);
  return block.rows.filter((row) => {
    if (selected.has(sourceKey(row.participant_source_id))) return false;
    return !q || normName(row.name).includes(q);
  });
}

function compareEmptyText(block: { group: AwardGroup; rows: ResultRow[] }) {
  const selected = compareIds.value[block.group.id] ?? [];
  if (selected.length >= block.rows.length) return "Все участники уже выбраны";
  if ((compareQuery.value[block.group.id] ?? "").trim()) return "Никого не найдено";
  return "Нет участников";
}

function toggleCompareMenu(groupId: number) {
  compareMenuFor.value = compareMenuFor.value === groupId ? null : groupId;
}

function onCompareInput(groupId: number, event: Event) {
  const value = (event.target as HTMLInputElement).value;
  compareQuery.value = { ...compareQuery.value, [groupId]: value };
  compareMenuFor.value = groupId;
}

function addToCompare(groupId: number, row: ResultRow) {
  const current = compareIds.value[groupId] ?? [];
  const id = sourceKey(row.participant_source_id);
  if (current.includes(id)) return;
  compareIds.value = { ...compareIds.value, [groupId]: [...current, id] };
  compareQuery.value = { ...compareQuery.value, [groupId]: "" };
  compareMenuFor.value = groupId;
}

function removeFromCompare(groupId: number, id: SourceId) {
  compareIds.value = {
    ...compareIds.value,
    [groupId]: (compareIds.value[groupId] ?? []).filter((item) => item !== sourceKey(id)),
  };
}

function clearCompare(groupId: number) {
  compareIds.value = { ...compareIds.value, [groupId]: [] };
  compareQuery.value = { ...compareQuery.value, [groupId]: "" };
  compareMenuFor.value = null;
}

function onCompareKeydown(groupId: number, block: { group: AwardGroup; rows: ResultRow[] }, event: KeyboardEvent) {
  if (event.key === "Enter") {
    const first = compareSuggestions(block)[0];
    if (first) {
      event.preventDefault();
      addToCompare(groupId, first);
    }
  }
}

function splitsOn(comparing: boolean) {
  return showSplits.value || comparing;
}

function isOk(status: string | null | undefined) {
  return (status || "OK") === "OK";
}

function statusRank(status: string | null | undefined) {
  const s = status || "";
  if (isOk(s)) return 0;
  if (s === "Дисквалификация" || s === "DSQ") return 1;
  if (s === "DNF") return 2;
  if (s === "Ошибка") return 3;
  if (s === "Не стартовал" || s === "DNS") return 4;
  return 5;
}

function statusLabel(status: string) {
  if (status === "Дисквалификация") return "DSQ";
  if (status === "Не стартовал") return "DNS";
  if (status === "DNF") return "DNF";
  return status;
}

function fmtHms(total: number) {
  const s = Math.max(0, total | 0);
  const hh = String(Math.floor(s / 3600)).padStart(2, "0");
  const mm = String(Math.floor((s % 3600) / 60)).padStart(2, "0");
  const ss = String(s % 60).padStart(2, "0");
  return `${hh}:${mm}:${ss}`;
}

function fmtOrientTime(total: number) {
  const s = Math.max(0, total | 0);
  const hh = Math.floor(s / 3600);
  const mm = Math.floor((s % 3600) / 60);
  const ss = s % 60;
  if (hh > 0) {
    return `${hh}:${String(mm).padStart(2, "0")}:${String(ss).padStart(2, "0")}`;
  }
  return `${mm}:${String(ss).padStart(2, "0")}`;
}

function resultSeconds(row: ResultRow) {
  if (row.result_seconds != null && row.result_seconds > 0) return row.result_seconds;
  return row.elapsed_seconds + 60 * (row.penalty_minutes || 0);
}

function resultCell(row: ResultRow) {
  if (isOk(row.status)) return fmtOrientTime(resultSeconds(row));
  return statusLabel(row.status);
}

function gapCell(row: ResultRow, leaderElapsed: number | null) {
  if (!isOk(row.status) || leaderElapsed == null) return "";
  const gap = row.elapsed_seconds - leaderElapsed;
  if (gap <= 0) return "—";
  return `+${fmtOrientTime(gap)}`;
}

function fmtSplit(sec: number) {
  return fmtHms(sec);
}

function splitText(sec: number, place: number | null) {
  return place != null ? `${fmtSplit(sec)} (${place})` : fmtSplit(sec);
}

function orientColspan(splitCount: number, comparing: boolean) {
  return 4 + (splitsOn(comparing) ? splitCount : 0);
}

function groupAnchor(id: number) {
  return `group-${id}`;
}

function syncNavHeight() {
  const height = navBarRef.value?.offsetHeight ?? navRef.value?.offsetHeight ?? 0;
  document.documentElement.style.setProperty("--nav-h", `${Math.max(height, 44)}px`);
}

function toggleNav() {
  navOpen.value = !navOpen.value;
}

function closeNav() {
  navOpen.value = false;
}

function onDocumentPointerDown(event: PointerEvent) {
  const target = event.target as HTMLElement | null;
  if (compareMenuFor.value != null && !target?.closest(".compare-box")) {
    compareMenuFor.value = null;
  }
  if (!navOpen.value || !navRef.value) return;
  if (navRef.value.contains(event.target as Node)) return;
  closeNav();
}

function onKeydown(event: KeyboardEvent) {
  if (event.key !== "Escape") return;
  if (compareMenuFor.value != null) {
    compareMenuFor.value = null;
    return;
  }
  closeNav();
}

async function scrollToGroup(id: number) {
  activeGroupId.value = id;
  navOpen.value = false;
  await nextTick();
  syncNavHeight();
  document.getElementById(groupAnchor(id))?.scrollIntoView({
    behavior: "smooth",
    block: "start",
  });
  history.replaceState(null, "", `#${groupAnchor(id)}`);
}

function setupObserver() {
  observer?.disconnect();
  const sections = document.querySelectorAll<HTMLElement>(".results-section");
  if (!sections.length) return;
  observer = new IntersectionObserver(
    (entries) => {
      const visible = entries
        .filter((entry) => entry.isIntersecting)
        .sort((a, b) => a.boundingClientRect.top - b.boundingClientRect.top);
      const top = visible[0]?.target as HTMLElement | undefined;
      const id = Number(top?.dataset.groupId);
      if (Number.isFinite(id) && id > 0) {
        activeGroupId.value = id;
      }
    },
    { rootMargin: "-18% 0px -70% 0px", threshold: [0, 0.1] },
  );
  sections.forEach((section) => observer!.observe(section));
}

function observeNav() {
  navResizeObserver?.disconnect();
  const el = navBarRef.value ?? navRef.value;
  if (!el) return;
  navResizeObserver = new ResizeObserver(() => syncNavHeight());
  navResizeObserver.observe(el);
  syncNavHeight();
}

async function afterRender() {
  await nextTick();
  observeNav();
  setupObserver();
  const hash = window.location.hash.replace(/^#/, "");
  const match = /^group-(-?\d+)$/.exec(hash);
  if (match) {
    const id = Number(match[1]);
    if (navGroups.value.some((group) => group.id === id)) {
      scrollToGroup(id);
      return;
    }
  }
  activeGroupId.value = navGroups.value[0]?.id ?? null;
}

function formatRuDate(raw: string | null | undefined) {
  if (!raw) return "";
  const match = /^(\d{4})-(\d{2})-(\d{2})/.exec(raw.trim());
  if (!match) return raw.trim();
  return `${match[3]}.${match[2]}.${match[1]}`;
}

function errorMessage(error: unknown) {
  const raw = error instanceof Error ? error.message : String(error);
  const text = raw.replace(/^Error:\s*/i, "").trim();
  if (/live event not found/i.test(text)) {
    return "Такого online-старта нет.";
  }
  return text || "Не удалось загрузить результаты.";
}

function eventApiUrl() {
  const slug = String(route.params.slug ?? "");
  return isLive.value ? `/api/live/${slug}` : `/api/events/${slug}`;
}

function sourceKey(id: SourceId) {
  return String(id);
}

function teamIdOf(row: ResultRow) {
  const id = Number(row.team_id);
  return Number.isFinite(id) && id > 0 ? id : 0;
}

function bibNum(bib: string) {
  const n = Number(String(bib).trim());
  return Number.isFinite(n) ? n : Number.MAX_SAFE_INTEGER;
}

function sortRogaineRows(rows: ResultRow[], orient: boolean) {
  if (orient) {
    return [...rows].sort((a, b) => statusRank(a.status) - statusRank(b.status));
  }
  if (rows.length < 2) return compactTeamPlaces(rows);
  const teamBest = new Map<number, number>();
  const teamBestStatus = new Map<number, number>();
  for (const row of rows) {
    const teamId = teamIdOf(row);
    if (!teamId) continue;
    const place = row.place ?? Number.MAX_SAFE_INTEGER;
    const prev = teamBest.get(teamId);
    if (prev == null || place < prev) teamBest.set(teamId, place);
    const rank = statusRank(row.status);
    const prevRank = teamBestStatus.get(teamId);
    if (prevRank == null || rank < prevRank) teamBestStatus.set(teamId, rank);
  }
  const sorted = [...rows].sort((a, b) => {
    const ta = teamIdOf(a);
    const tb = teamIdOf(b);
    const sa = (ta ? teamBestStatus.get(ta) : null) ?? statusRank(a.status);
    const sb = (tb ? teamBestStatus.get(tb) : null) ?? statusRank(b.status);
    if (sa !== sb) return sa - sb;
    const pa = (ta ? teamBest.get(ta) : null) ?? a.place ?? Number.MAX_SAFE_INTEGER;
    const pb = (tb ? teamBest.get(tb) : null) ?? b.place ?? Number.MAX_SAFE_INTEGER;
    if (pa !== pb) return pa - pb;
    if ((ta ? 0 : 1) !== (tb ? 0 : 1)) return (ta ? 0 : 1) - (tb ? 0 : 1);
    if (ta !== tb) return ta - tb;
    const pla = a.place ?? Number.MAX_SAFE_INTEGER;
    const plb = b.place ?? Number.MAX_SAFE_INTEGER;
    if (pla !== plb) return pla - plb;
    if (b.points_final !== a.points_final) return b.points_final - a.points_final;
    if (a.elapsed_seconds !== b.elapsed_seconds) return a.elapsed_seconds - b.elapsed_seconds;
    return bibNum(a.bib) - bibNum(b.bib);
  });
  return compactTeamPlaces(sorted);
}

function uniqueOverallRows(rows: ResultRow[]): ResultRow[] {
  const seen = new Set<string>();
  const out: ResultRow[] = [];
  for (const row of rows) {
    const key = sourceKey(row.participant_source_id);
    if (seen.has(key)) continue;
    seen.add(key);
    out.push(row);
  }
  return out;
}

function rankOverallRows(rows: ResultRow[]): ResultRow[] {
  const teamBest = new Map<number, { points: number; time: number }>();
  const teamBestStatus = new Map<number, number>();
  for (const row of rows) {
    const teamId = teamIdOf(row);
    if (!teamId) continue;
    const rank = statusRank(row.status);
    const prevRank = teamBestStatus.get(teamId);
    if (prevRank == null || rank < prevRank) teamBestStatus.set(teamId, rank);
    if (!isOk(row.status)) continue;
    const prev = teamBest.get(teamId);
    if (
      !prev ||
      row.points_final > prev.points ||
      (row.points_final === prev.points && row.elapsed_seconds < prev.time)
    ) {
      teamBest.set(teamId, { points: row.points_final, time: row.elapsed_seconds });
    }
  }
  const sorted = [...rows].sort((a, b) => {
    const ta = teamIdOf(a);
    const tb = teamIdOf(b);
    const okA = (ta && teamBestStatus.has(ta) ? teamBestStatus.get(ta)! : statusRank(a.status));
    const okB = (tb && teamBestStatus.has(tb) ? teamBestStatus.get(tb)! : statusRank(b.status));
    if (okA !== okB) return okA - okB;
    const sa = ta && teamBest.has(ta) ? teamBest.get(ta)! : { points: a.points_final, time: a.elapsed_seconds };
    const sb = tb && teamBest.has(tb) ? teamBest.get(tb)! : { points: b.points_final, time: b.elapsed_seconds };
    if (sa.points !== sb.points) return sb.points - sa.points;
    if (sa.time !== sb.time) return sa.time - sb.time;
    if ((ta ? 0 : 1) !== (tb ? 0 : 1)) return (ta ? 0 : 1) - (tb ? 0 : 1);
    if (ta !== tb) return ta - tb;
    if (a.points_final !== b.points_final) return b.points_final - a.points_final;
    if (a.elapsed_seconds !== b.elapsed_seconds) return a.elapsed_seconds - b.elapsed_seconds;
    return bibNum(a.bib) - bibNum(b.bib);
  });
  const units = new Map<string, { points: number; time: number }>();
  const order: string[] = [];
  for (const row of sorted) {
    if (!isOk(row.status)) continue;
    const key = teamIdOf(row) > 0 ? `t${teamIdOf(row)}` : `p${sourceKey(row.participant_source_id)}`;
    const unit = units.get(key);
    if (!unit) {
      units.set(key, { points: row.points_final, time: row.elapsed_seconds });
      order.push(key);
    } else if (
      row.points_final > unit.points ||
      (row.points_final === unit.points && row.elapsed_seconds < unit.time)
    ) {
      unit.points = row.points_final;
      unit.time = row.elapsed_seconds;
    }
  }
  let place = 1;
  let seen = 0;
  let prev: { points: number; time: number } | null = null;
  const placeOf = new Map<string, number>();
  for (const key of order) {
    const unit = units.get(key);
    if (!unit) continue;
    seen += 1;
    if (!prev || prev.points !== unit.points || prev.time !== unit.time) {
      place = seen;
      prev = unit;
    }
    placeOf.set(key, place);
  }
  return sorted.map((row) => {
    if (!isOk(row.status)) return { ...row, place: null };
    const key = teamIdOf(row) > 0 ? `t${teamIdOf(row)}` : `p${sourceKey(row.participant_source_id)}`;
    return { ...row, place: placeOf.get(key) ?? null };
  });
}

function compactTeamPlaces(rows: ResultRow[]): ResultRow[] {
  const units = new Map<string, { indices: number[]; rank: number }>();
  const order: string[] = [];
  rows.forEach((row, index) => {
    if (!isOk(row.status)) return;
    const key = teamIdOf(row) > 0 ? `t${teamIdOf(row)}` : `p${sourceKey(row.participant_source_id)}`;
    const rank = row.place ?? Number.MAX_SAFE_INTEGER;
    const unit = units.get(key);
    if (!unit) {
      units.set(key, { indices: [index], rank });
      order.push(key);
      return;
    }
    unit.indices.push(index);
    if (rank < unit.rank) unit.rank = rank;
  });
  const counts = new Map<number, number>();
  for (const key of order) {
    const rank = units.get(key)?.rank ?? Number.MAX_SAFE_INTEGER;
    counts.set(rank, (counts.get(rank) ?? 0) + 1);
  }
  const ranks = [...counts.keys()].sort((a, b) => a - b);
  const rankToPlace = new Map<number, number>();
  let place = 1;
  for (const rank of ranks) {
    rankToPlace.set(rank, place);
    place += counts.get(rank) ?? 1;
  }
  return rows.map((row) => {
    if (!isOk(row.status)) return { ...row, place: null };
    const key = teamIdOf(row) > 0 ? `t${teamIdOf(row)}` : `p${sourceKey(row.participant_source_id)}`;
    const unit = units.get(key);
    return { ...row, place: unit ? rankToPlace.get(unit.rank) ?? row.place : row.place };
  });
}

function teamPos(rows: ResultRow[], index: number): TeamPos {
  const row = rows[index];
  if (!row) return "none";
  const teamId = teamIdOf(row);
  if (!teamId) return "none";
  const prev = index > 0 ? teamIdOf(rows[index - 1]) : 0;
  const next = index + 1 < rows.length ? teamIdOf(rows[index + 1]) : 0;
  const samePrev = prev === teamId;
  const sameNext = next === teamId;
  if (!samePrev && !sameNext) return "only";
  if (!samePrev && sameNext) return "start";
  if (samePrev && sameNext) return "mid";
  return "end";
}

function displayPlace(rows: ResultRow[], index: number) {
  const pos = teamPos(rows, index);
  if (pos === "mid" || pos === "end") return "";
  const place = rows[index]?.place;
  return place != null ? String(place) : "—";
}

function personHref(slug: string, sourceId: SourceId, groupId: number) {
  const prefix = isLive.value ? "/live" : "/events";
  return `${prefix}/${slug}/p/${sourceKey(sourceId)}?g=${groupId}`;
}

const updatedLabel = computed(() => {
  if (!updatedAt.value) return "";
  return updatedAt.value.toLocaleTimeString("ru-RU", {
    hour: "2-digit",
    minute: "2-digit",
    second: "2-digit",
  });
});

async function goToPublished() {
  if (!isLive.value) return;
  stopLiveUpdates();
  await replaceWithPublished(router, route);
}

async function load(silent = false) {
  if (!silent) {
    loading.value = true;
    error.value = "";
    if (!isLive.value) event.value = null;
    observer?.disconnect();
  }
  let redirected = false;
  try {
    const res = await fetch(`${eventApiUrl()}?t=${Date.now()}`, { cache: "no-store" });
    if (isLive.value && isPublishedGone(res)) {
      redirected = true;
      await goToPublished();
      return;
    }
    if (!res.ok) throw new Error(await res.text());
    const next = (await res.json()) as EventDetail;
    if (silent && event.value && next.revision === event.value.revision) {
      return;
    }
    event.value = next;
    updatedAt.value = next.published_at ? new Date(next.published_at) : new Date();
    await afterRender();
    error.value = "";
  } catch (e) {
    if (!silent || !event.value) {
      error.value = errorMessage(e);
      if (!silent) event.value = null;
    }
  } finally {
    if (!silent && !redirected) loading.value = false;
  }
}

function stopLiveUpdates() {
  liveSource?.close();
  liveSource = null;
  if (livePoll != null) {
    window.clearInterval(livePoll);
    livePoll = null;
  }
}

function startLivePoll() {
  if (livePoll != null) return;
  livePoll = window.setInterval(() => {
    void load(true);
  }, 3000);
}

function startLiveUpdates() {
  stopLiveUpdates();
  if (!isLive.value) return;
  startLivePoll();
  const slug = String(route.params.slug ?? "");
  try {
    liveSource = new EventSource(`/api/live/${slug}/stream`);
    liveSource.addEventListener("revision", () => {
      liveConnected.value = true;
      void load(true);
    });
    liveSource.addEventListener("published", () => {
      void goToPublished();
    });
    liveSource.onopen = () => {
      liveConnected.value = true;
    };
    liveSource.onerror = () => {
      liveConnected.value = false;
    };
  } catch {
    liveConnected.value = false;
  }
}

onMounted(() => {
  load().then(() => startLiveUpdates());
  document.addEventListener("pointerdown", onDocumentPointerDown);
  window.addEventListener("keydown", onKeydown);
});
watch(() => [String(route.params.slug ?? ""), isLive.value], () => {
  navOpen.value = false;
  showSplits.value = false;
  compareIds.value = {};
  compareQuery.value = {};
  compareMenuFor.value = null;
  load().then(() => startLiveUpdates());
});
watch(showSplits, () => {
  void nextTick(() => {
    observeNav();
    setupObserver();
  });
});
watch(compareIds, () => {
  void nextTick(() => {
    observeNav();
    setupObserver();
  });
});
onBeforeUnmount(() => {
  observer?.disconnect();
  navResizeObserver?.disconnect();
  document.removeEventListener("pointerdown", onDocumentPointerDown);
  window.removeEventListener("keydown", onKeydown);
  document.documentElement.style.removeProperty("--nav-h");
  stopLiveUpdates();
});
</script>

<template>
  <p v-if="error" class="err">{{ error }}</p>
  <PageLoading v-else-if="loading" label="Загрузка результатов…" />
  <template v-else-if="event">
    <p v-if="!isLive" class="back-link">
      <router-link to="/results">← Все результаты</router-link>
    </p>
    <h1>
      {{ event.title }}
      <span v-if="isLive && !awaitingResults" class="live-badge">онлайн</span>
    </h1>
    <p class="muted event-date">
      {{ event.competition_date || "дата не указана" }}
      · {{ sportKindLabel(event.sport_kind) }}
      <template v-if="isLive && !awaitingResults && updatedLabel">
        · обновлено {{ updatedLabel }}{{ liveConnected ? "" : " · ожидание связи" }}
      </template>
    </p>
    <StartGallery v-if="!isLive" :photos="event.photos ?? []" />
    <p v-if="awaitingResults" class="muted awaiting-results">{{ awaitingResultsText }}</p>

    <label v-if="isOrient && !awaitingResults" class="splits-toggle" :class="{ 'is-on': showSplits }">
      <input v-model="showSplits" type="checkbox" />
      <span class="splits-toggle-text">
        <strong>Сплиты</strong>
        <small>время и место на перегоне и от старта</small>
      </span>
    </label>

    <template v-if="!awaitingResults">
    <nav
      v-if="navGroups.length"
      ref="navRef"
      class="group-nav"
      :class="{ 'is-open': navOpen }"
      :aria-label="groupNavLabel"
    >
      <button
        ref="navBarRef"
        type="button"
        class="group-nav-bar"
        :aria-expanded="navOpen"
        aria-controls="group-nav-panel"
        @click="toggleNav"
      >
        <span>{{ groupNavAllLabel }}</span>
        <svg class="group-nav-icon" viewBox="0 0 20 20" aria-hidden="true">
          <path
            d="M5 7.5 10 12.5 15 7.5"
            fill="none"
            stroke="currentColor"
            stroke-width="1.8"
            stroke-linecap="round"
            stroke-linejoin="round"
          />
        </svg>
      </button>
      <div v-show="navOpen" id="group-nav-panel" class="group-nav-panel">
        <a
          v-for="group in navGroups"
          :id="`nav-${group.id}`"
          :key="group.id"
          class="group-nav-item"
          :class="{ active: group.id === activeGroupId }"
          :href="`#${groupAnchor(group.id)}`"
          @click.prevent="scrollToGroup(group.id)"
        >
          {{ group.name }}
        </a>
      </div>
    </nav>

    <section
      v-for="block in displayedResults"
      :id="groupAnchor(block.group.id)"
      :key="block.group.id"
      class="results-section"
      :data-group-id="block.group.id"
    >
      <h2>{{ block.group.name }}</h2>
      <div v-if="isOrient" class="compare-box">
        <div class="compare-search" :class="{ 'is-open': compareMenuFor === block.group.id }">
          <input
            :value="compareQuery[block.group.id] ?? ''"
            type="text"
            role="combobox"
            autocomplete="off"
            placeholder="Добавить к сравнению"
            :aria-label="`Добавить к сравнению на дистанции ${block.group.name}`"
            :aria-expanded="compareMenuFor === block.group.id"
            aria-haspopup="listbox"
            @focus="compareMenuFor = block.group.id"
            @click="compareMenuFor = block.group.id"
            @input="onCompareInput(block.group.id, $event)"
            @keydown="onCompareKeydown(block.group.id, block, $event)"
          />
          <button
            type="button"
            class="compare-caret"
            tabindex="-1"
            :aria-label="compareMenuFor === block.group.id ? 'Скрыть список' : 'Показать список участников'"
            @mousedown.prevent="toggleCompareMenu(block.group.id)"
          >
            <svg viewBox="0 0 20 20" aria-hidden="true">
              <path
                d="M5 7.5 10 12.5 15 7.5"
                fill="none"
                stroke="currentColor"
                stroke-width="1.8"
                stroke-linecap="round"
                stroke-linejoin="round"
              />
            </svg>
          </button>
          <ul
            v-if="compareMenuFor === block.group.id"
            class="compare-suggest"
            role="listbox"
          >
            <li v-if="!compareSuggestions(block).length" class="compare-suggest-empty">
              {{ compareEmptyText(block) }}
            </li>
            <li v-for="row in compareSuggestions(block)" :key="row.participant_source_id">
              <button type="button" @mousedown.prevent="addToCompare(block.group.id, row)">
                <span>{{ row.name }}</span>
                <span class="compare-suggest-meta">{{ row.place ?? "—" }}</span>
              </button>
            </li>
          </ul>
        </div>
        <div v-if="selectedRows(block).length" class="compare-chips">
          <button
            v-for="row in selectedRows(block)"
            :key="row.participant_source_id"
            type="button"
            class="compare-chip"
            :title="`Убрать ${row.name}`"
            @click="removeFromCompare(block.group.id, row.participant_source_id)"
          >
            {{ row.name }}
            <span aria-hidden="true">×</span>
          </button>
          <button type="button" class="compare-reset" @click="clearCompare(block.group.id)">
            Сбросить
          </button>
        </div>
        <p v-if="selectedRows(block).length === 1" class="muted compare-hint">
          Выберите ещё одного участника этой дистанции
        </p>
        <p v-else-if="block.comparing" class="muted compare-hint">
          Сравнение {{ block.viewRows.length }} участников · места на перегонах среди выбранных
        </p>
      </div>
      <div class="card table-wrap" :class="{ 'rogaine-results': !isOrient }">
        <table
          class="results-table"
          :class="{ compact: isOrient, 'is-rogaine': !isOrient, 'with-splits': isOrient && splitsOn(block.comparing) }"
        >
          <thead>
            <tr>
              <th>Место</th>
              <th v-if="!isOrient" class="team-brace-col" title="Команда"></th>
              <th v-if="!isOrient">Номер</th>
              <th class="col-name">Имя</th>
              <th v-if="block.showFormat">Формат</th>
              <th v-if="!isOrient" class="col-aux">Очки</th>
              <th v-if="!isOrient" class="col-aux">Штраф</th>
              <th v-if="!isOrient">Итог</th>
              <th>Время</th>
              <th v-if="isOrient">Отставание</th>
              <th v-if="!isOrient">Статус</th>
              <th
                v-for="col in isOrient && splitsOn(block.comparing) ? block.splitCols : []"
                :key="col.label"
                class="col-split"
              >
                {{ col.label }}
              </th>
            </tr>
          </thead>
          <tbody>
            <tr v-if="!block.viewRows.length">
              <td :colspan="isOrient ? orientColspan(block.splitCols.length, block.comparing) : block.showFormat ? 10 : 9">
                {{ emptyGroupText }}
              </td>
            </tr>
            <tr
              v-for="(row, rowIndex) in block.viewRows"
              :key="row.participant_source_id"
              :class="{ 'row-team-block-start': !isOrient && (teamPos(block.viewRows, rowIndex) === 'start' || teamPos(block.viewRows, rowIndex) === 'only') }"
            >
              <td>{{ isOrient ? (row.place ?? "—") : displayPlace(block.viewRows, rowIndex) }}</td>
              <td v-if="!isOrient" class="team-brace-col" aria-hidden="true">
                <span
                  v-if="teamPos(block.viewRows, rowIndex) !== 'none'"
                  class="team-brace"
                  :class="`team-brace-${teamPos(block.viewRows, rowIndex)}`"
                >
                  <span class="team-brace-rail"></span>
                </span>
              </td>
              <td v-if="!isOrient">
                <router-link
                  class="bib"
                  :to="personHref(event.slug, row.participant_source_id, row.award_group_id || block.group.id)"
                >
                  {{ row.bib }}
                </router-link>
              </td>
              <td class="col-name">
                <router-link
                  class="bib"
                  :to="personHref(event.slug, row.participant_source_id, row.award_group_id || block.group.id)"
                >
                  {{ row.name }}
                </router-link>
              </td>
              <td v-if="block.showFormat">{{ row.format_name || "—" }}</td>
              <td v-if="!isOrient" class="col-aux">{{ row.points_raw }}</td>
              <td v-if="!isOrient" class="col-aux">{{ row.penalty_points }}</td>
              <td v-if="!isOrient">{{ row.points_final }}</td>
              <td class="col-time">{{ isOrient ? resultCell(row) : fmtHms(row.elapsed_seconds) }}</td>
              <td v-if="isOrient" class="col-gap">{{ gapCell(row, block.viewLeader) }}</td>
              <td v-if="!isOrient">{{ row.status }}</td>
              <td
                v-for="(cell, colIndex) in isOrient && splitsOn(block.comparing) ? block.viewSplitCells[rowIndex] ?? [] : []"
                :key="`${row.participant_source_id}-${block.splitCols[colIndex]?.label ?? colIndex}`"
                class="col-split"
              >
                <template v-if="cell">
                  <div class="split-leg" :class="{ best: cell.splitPlace === 1 }">
                    {{ splitText(cell.splitSec, cell.splitPlace) }}
                  </div>
                  <div class="split-cum">
                    {{ splitText(cell.cumSec, cell.cumPlace) }}
                  </div>
                </template>
              </td>
            </tr>
          </tbody>
        </table>
        <ul v-if="!isOrient" class="rogaine-cards">
          <li v-if="!block.viewRows.length" class="rogaine-card-empty">{{ emptyGroupText }}</li>
          <li
            v-for="(row, rowIndex) in block.viewRows"
            :key="`m-${row.participant_source_id}`"
            class="rogaine-card"
            :class="{
              'is-team-start': teamPos(block.viewRows, rowIndex) === 'start' || teamPos(block.viewRows, rowIndex) === 'only',
              'is-team-cont': teamPos(block.viewRows, rowIndex) === 'mid' || teamPos(block.viewRows, rowIndex) === 'end',
            }"
          >
            <span class="rogaine-card-place">{{ displayPlace(block.viewRows, rowIndex) }}</span>
            <div class="rogaine-card-main">
              <router-link
                class="bib"
                :to="personHref(event.slug, row.participant_source_id, row.award_group_id || block.group.id)"
              >
                <span class="rogaine-card-bib">{{ row.bib }}</span>
                {{ row.name }}
              </router-link>
              <p class="rogaine-card-meta">
                <template v-if="block.showFormat">{{ row.format_name || "—" }} · </template>
                {{ fmtHms(row.elapsed_seconds) }}
                <span v-if="row.status && row.status !== 'OK'"> · {{ row.status }}</span>
              </p>
            </div>
            <span class="rogaine-card-score">{{ row.points_final }}</span>
          </li>
        </ul>
      </div>
    </section>
    </template>
  </template>
</template>
