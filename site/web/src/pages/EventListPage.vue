<script setup lang="ts">
import { computed, onMounted, ref, watch } from "vue";
import { useRoute, useRouter } from "vue-router";
import PageLoading from "../components/PageLoading.vue";
import StartRow from "../components/StartRow.vue";
import { monthKey, monthTitle, orderedBounds } from "../startDate";

type EventListItem = {
  slug: string;
  title: string;
  competition_date: string | null;
  sport_kind: string;
  participant_count: number;
  cover_url?: string | null;
};

type EventListPage = {
  items: EventListItem[];
  total: number;
  page: number;
  per_page: number;
};

const route = useRoute();
const router = useRouter();
const page = ref<EventListPage | null>(null);
const error = ref("");
const loading = ref(true);

const kind = computed(() => String(route.query.kind ?? ""));
const from = computed(() => String(route.query.from ?? ""));
const to = computed(() => String(route.query.to ?? ""));
const shownFrom = ref(from.value);
const shownTo = ref(to.value);
const pageNo = computed(() => Math.max(1, Number(route.query.page ?? 1) || 1));
const groups = computed(() => {
  const buckets = new Map<string, EventListItem[]>();
  for (const item of page.value?.items ?? []) {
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

const pageCount = computed(() => {
  if (!page.value) return 1;
  return Math.max(1, Math.ceil(page.value.total / page.value.per_page));
});

function showDates(next: { from: string; to: string }) {
  shownFrom.value = next.from;
  shownTo.value = next.to;
}

function onDate(bound: "from" | "to", event: Event) {
  const input = event.target as HTMLInputElement;
  const next = orderedBounds(
    bound === "from" ? input.value : shownFrom.value,
    bound === "to" ? input.value : shownTo.value,
  );
  showDates(next);
  setQuery({ ...next, page: 1 });
}

function setQuery(patch: Record<string, string | number | undefined>) {
  const next = { ...route.query, ...patch };
  for (const key of Object.keys(next)) {
    if (next[key] === "" || next[key] === undefined) {
      delete next[key];
    }
  }
  router.replace({ query: next });
}

async function load() {
  loading.value = true;
  error.value = "";
  const params = new URLSearchParams();
  if (kind.value) params.set("kind", kind.value);
  if (from.value) params.set("from", from.value);
  if (to.value) params.set("to", to.value);
  params.set("page", String(pageNo.value));
  params.set("per_page", "20");
  try {
    const res = await fetch(`/api/events?${params.toString()}`);
    if (!res.ok) throw new Error(await res.text());
    page.value = await res.json();
  } catch (e) {
    error.value = String(e);
    page.value = null;
  } finally {
    loading.value = false;
  }
}

watch(
  () => [from.value, to.value],
  () => {
    const next = orderedBounds(from.value, to.value);
    showDates(next);
    if (next.from === from.value && next.to === to.value) return;
    setQuery(next);
  },
  { immediate: true },
);

watch(
  () => [route.query.kind, route.query.from, route.query.to, route.query.page],
  load,
  { immediate: false },
);
onMounted(load);
</script>

<template>
  <h1>Результаты</h1>
  <div class="filters">
    <div class="chip-row" role="group" aria-label="Вид">
      <button
        class="chip"
        :class="{ 'is-on': kind === '' }"
        type="button"
        @click="setQuery({ kind: '', page: 1 })"
      >
        Все
      </button>
      <button
        class="chip"
        :class="{ 'is-on': kind === 'orient' }"
        type="button"
        @click="setQuery({ kind: 'orient', page: 1 })"
      >
        Ориентирование
      </button>
      <button
        class="chip"
        :class="{ 'is-on': kind === 'marking' }"
        type="button"
        @click="setQuery({ kind: 'marking', page: 1 })"
      >
        Маркировка
      </button>
      <button
        class="chip"
        :class="{ 'is-on': kind === 'rogaine' }"
        type="button"
        @click="setQuery({ kind: 'rogaine', page: 1 })"
      >
        Рогейн
      </button>
    </div>
    <div class="chip-row filters-dates">
      <input
        class="chip chip-date"
        type="date"
        aria-label="Дата с"
        :key="`from-${shownFrom}`"
        :value="shownFrom"
        @change="onDate('from', $event)"
      />
      <span class="filters-dates-dash" aria-hidden="true">—</span>
      <input
        class="chip chip-date"
        type="date"
        aria-label="Дата по"
        :key="`to-${shownTo}`"
        :value="shownTo"
        @change="onDate('to', $event)"
      />
    </div>
  </div>

  <p v-if="error" class="err">{{ error }}</p>
  <PageLoading v-else-if="loading" label="Загрузка списка стартов…" />
  <p v-else-if="page && !page.items.length" class="muted">Нет стартов по выбранным фильтрам.</p>
  <div v-else-if="page" class="start-months">
    <section v-for="group in groups" :key="group.key || 'undated'">
      <h2 class="start-month">{{ group.title }}</h2>
      <div class="start-list">
        <StartRow
          v-for="event in group.rows"
          :key="event.slug"
          :to="`/events/${event.slug}`"
          :title="event.title"
          :date="event.competition_date"
          :sport-kind="event.sport_kind"
          :cover-url="event.cover_url"
          :meta="`участников ${event.participant_count}`"
        />
      </div>
    </section>
  </div>

  <nav v-if="page && page.total > page.per_page" class="pager" aria-label="Страницы">
    <button type="button" :disabled="pageNo <= 1" @click="setQuery({ page: pageNo - 1 })">
      Назад
    </button>
    <span class="muted">{{ pageNo }} из {{ pageCount }}</span>
    <button type="button" :disabled="pageNo >= pageCount" @click="setQuery({ page: pageNo + 1 })">
      Вперёд
    </button>
  </nav>
</template>
