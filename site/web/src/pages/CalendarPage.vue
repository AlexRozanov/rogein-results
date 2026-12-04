<script setup lang="ts">
import { computed, ref, watch } from "vue";
import { useRoute, useRouter } from "vue-router";
import { richTextHtml } from "../bulletin";
import PageLoading from "../components/PageLoading.vue";
import StartRow from "../components/StartRow.vue";
import { isPastDate, monthKey, monthTitle } from "../startDate";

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

const period = computed(() => {
  const value = String(route.query.period ?? "upcoming");
  return PERIODS.some((item) => item.id === value) ? value : "upcoming";
});
const kind = computed(() => String(route.query.kind ?? ""));
const from = computed(() => String(route.query.from ?? ""));
const to = computed(() => String(route.query.to ?? ""));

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

function setQuery(patch: Record<string, string | undefined>) {
  const next: Record<string, string> = {};
  const source = { ...route.query, ...patch };
  for (const [key, value] of Object.entries(source)) {
    if (typeof value === "string" && value) next[key] = value;
  }
  if (next.period === "upcoming") delete next.period;
  router.replace({ query: next });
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
    return { text: "Запись позже", tone: "quiet" };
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
        @click="setQuery({ period: item.id })"
      >
        {{ item.label }}
      </button>
    </div>
    <div class="chip-row" role="group" aria-label="Вид">
      <button class="chip" :class="{ 'is-on': kind === '' }" type="button" @click="setQuery({ kind: '' })">
        Все
      </button>
      <button
        class="chip"
        :class="{ 'is-on': kind === 'orient' }"
        type="button"
        @click="setQuery({ kind: 'orient' })"
      >
        Ориентирование
      </button>
      <button
        class="chip"
        :class="{ 'is-on': kind === 'rogaine' }"
        type="button"
        @click="setQuery({ kind: 'rogaine' })"
      >
        Рогейн
      </button>
    </div>
    <div class="chip-row filters-dates">
      <input
        class="chip chip-date"
        type="date"
        aria-label="Дата с"
        :value="from"
        @change="setQuery({ from: ($event.target as HTMLInputElement).value })"
      />
      <span class="filters-dates-dash" aria-hidden="true">—</span>
      <input
        class="chip chip-date"
        type="date"
        aria-label="Дата по"
        :value="to"
        @change="setQuery({ to: ($event.target as HTMLInputElement).value })"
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
          :cover-url="item.cover_url"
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
