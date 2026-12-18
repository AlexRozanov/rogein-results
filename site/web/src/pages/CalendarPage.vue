<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useRoute, useRouter } from "vue-router";
import { richTextHtml } from "../bulletin";
import PageLoading from "../components/PageLoading.vue";
import StartRow from "../components/StartRow.vue";
import {
  applyCalendarRange,
  dayBefore,
  isPastDate,
  monthKey,
  monthTitle,
  normalizeCalendarRange,
  todayIso,
  type CalendarPeriod,
  type CalendarRange,
} from "../startDate";

type CalendarItem = {
  slug: string;
  title: string;
  competition_date: string | null;
  sport_kind: string;
  summary: string;
  has_protocol: boolean;
  href: string;
  cover_url: string | null;
  participant_count: number | null;
  registration_url: string | null;
};

const PERIODS = [
  { id: "upcoming", label: "Предстоящие" },
  { id: "month", label: "Этот месяц" },
  { id: "past", label: "Прошедшие" },
  { id: "all", label: "Все" },
] as const;

const route = useRoute();
const router = useRouter();
const items = ref<CalendarItem[]>([]);
const error = ref("");
const loading = ref(true);

const period = computed((): CalendarPeriod => {
  const value = String(route.query.period ?? "upcoming");
  return PERIODS.some((item) => item.id === value) ? (value as CalendarPeriod) : "upcoming";
});
const kind = computed(() => String(route.query.kind ?? ""));
const from = computed(() => String(route.query.from ?? ""));
const to = computed(() => String(route.query.to ?? ""));
const shownFrom = ref(from.value);
const shownTo = ref(to.value);

const groups = computed(() => {
  const buckets = new Map<string, CalendarItem[]>();
  for (const item of items.value) {
    const key = monthKey(item.competition_date);
    const list = buckets.get(key) ?? [];
    list.push(item);
    buckets.set(key, list);
  }
  return [...buckets.entries()].map(([key, rows]) => ({
    key,
    title: monthTitle(key),
    rows,
  }));
});

function rangeNow(): CalendarRange {
  return { period: period.value, from: from.value, to: to.value };
}

function writeRange(next: CalendarRange) {
  const query: Record<string, string> = {};
  for (const [key, value] of Object.entries(route.query)) {
    if (key === "period" || key === "from" || key === "to") continue;
    if (typeof value === "string" && value) query[key] = value;
  }
  if (next.period !== "upcoming") query.period = next.period;
  if (next.from) query.from = next.from;
  if (next.to) query.to = next.to;
  const unchanged =
    String(route.query.period ?? "") === (query.period ?? "") &&
    String(route.query.from ?? "") === (query.from ?? "") &&
    String(route.query.to ?? "") === (query.to ?? "");
  if (unchanged) return;
  router.replace({ query });
}

function publish(next: CalendarRange) {
  shownFrom.value = next.from;
  shownTo.value = next.to;
  writeRange(next);
}

function setPeriod(next: CalendarPeriod) {
  publish(applyCalendarRange(rangeNow(), { period: next }));
}

function setKind(value: string) {
  const query: Record<string, string> = {};
  for (const [key, raw] of Object.entries(route.query)) {
    if (typeof raw === "string" && raw) query[key] = raw;
  }
  if (value) query.kind = value;
  else delete query.kind;
  router.replace({ query });
}

const today = computed(() => todayIso());
const dateMin = computed(() => (period.value === "upcoming" ? today.value : undefined));
const dateMax = computed(() => (period.value === "past" ? dayBefore(today.value) : undefined));

function onDate(bound: "from" | "to", event: Event) {
  const input = event.target as HTMLInputElement;
  publish(applyCalendarRange(rangeNow(), { [bound]: input.value }));
}

function meta(item: CalendarItem): string {
  if (item.has_protocol && item.participant_count != null) {
    return `участников ${item.participant_count}`;
  }
  return "";
}

function side(item: CalendarItem): { text: string; tone: "go" | "quiet"; href?: string } {
  const past = isPastDate(item.competition_date);
  if (!past && !item.has_protocol && item.registration_url) {
    return { text: "Регистрация", tone: "go", href: item.registration_url };
  }
  if (!past && !item.has_protocol) {
    return { text: "Регистрация позже", tone: "quiet" };
  }
  if (item.has_protocol) {
    return { text: "Результаты", tone: "go" };
  }
  return { text: "Нет протокола", tone: "quiet" };
}

async function load() {
  loading.value = true;
  error.value = "";
  const params = new URLSearchParams();
  params.set("period", period.value);
  if (kind.value) params.set("kind", kind.value);
  if (from.value) params.set("from", from.value);
  if (to.value) params.set("to", to.value);
  try {
    const res = await fetch(`/api/calendar?${params.toString()}`);
    if (!res.ok) throw new Error(await res.text());
    items.value = await res.json();
  } catch (e) {
    error.value = String(e);
    items.value = [];
  } finally {
    loading.value = false;
  }
}

watch(
  () => [period.value, from.value, to.value],
  () => {
    const next = normalizeCalendarRange(rangeNow());
    shownFrom.value = next.from;
    shownTo.value = next.to;
    writeRange(next);
  },
  { immediate: true },
);

watch(() => [route.query.period, route.query.kind, route.query.from, route.query.to], load, {
  immediate: true,
});
</script>

<template>
  <h1>Календарь</h1>
  <div class="filters">
    <div class="chip-row" role="group" aria-label="Период">
      <button
        v-for="item in PERIODS"
        :key="item.id"
        class="chip"
        :class="{ 'is-on': period === item.id }"
        type="button"
        @click="setPeriod(item.id)"
      >
        {{ item.label }}
      </button>
    </div>
    <div class="chip-row" role="group" aria-label="Вид">
      <button class="chip" :class="{ 'is-on': kind === '' }" type="button" @click="setKind('')">
        Все
      </button>
      <button
        class="chip"
        :class="{ 'is-on': kind === 'orient' }"
        type="button"
        @click="setKind('orient')"
      >
        Ориентирование
      </button>
      <button
        class="chip"
        :class="{ 'is-on': kind === 'marking' }"
        type="button"
        @click="setKind('marking')"
      >
        Маркировка
      </button>
      <button
        class="chip"
        :class="{ 'is-on': kind === 'rogaine' }"
        type="button"
        @click="setKind('rogaine')"
      >
        Рогейн
      </button>
    </div>
    <div class="chip-row filters-dates">
      <input
        :key="`from-${shownFrom}`"
        class="chip chip-date"
        type="date"
        aria-label="Дата с"
        :value="shownFrom"
        :min="dateMin"
        :max="dateMax"
        @change="onDate('from', $event)"
      />
      <span class="filters-dates-dash" aria-hidden="true">—</span>
      <input
        :key="`to-${shownTo}`"
        class="chip chip-date"
        type="date"
        aria-label="Дата по"
        :value="shownTo"
        :min="dateMin"
        :max="dateMax"
        @change="onDate('to', $event)"
      />
    </div>
  </div>

  <p v-if="error" class="err">{{ error }}</p>
  <PageLoading v-else-if="loading" label="Загрузка календаря…" />
  <p v-else-if="!items.length" class="muted">Нет стартов по выбранным фильтрам.</p>
  <div v-else class="start-months">
    <section v-for="group in groups" :key="group.key || 'undated'">
      <h2 class="start-month">{{ group.title }}</h2>
      <div class="start-list">
        <StartRow
          v-for="item in group.rows"
          :key="`${item.href}-${item.slug}`"
          :to="item.href"
          :title="item.title"
          :date="item.competition_date"
          :sport-kind="item.sport_kind"
          :summary-html="!item.has_protocol && item.summary ? richTextHtml(item.summary) : ''"
          :meta="meta(item)"
          :side="side(item).text"
          :side-tone="side(item).tone"
          :side-href="side(item).href"
        />
      </div>
    </section>
  </div>
</template>
