<script setup lang="ts">
import { onMounted, ref } from "vue";
import PageLoading from "../components/PageLoading.vue";
import StartRow from "../components/StartRow.vue";

type EventListItem = {
  slug: string;
  title: string;
  competition_date: string | null;
  sport_kind: string;
  participant_count: number;
  cover_url?: string | null;
};

const latest = ref<EventListItem[]>([]);
const error = ref("");
const loading = ref(true);

onMounted(async () => {
  loading.value = true;
  try {
    const res = await fetch("/api/events?per_page=3");
    if (!res.ok) throw new Error(await res.text());
    const page = await res.json();
    latest.value = page.items ?? [];
  } catch (e) {
    error.value = String(e);
  } finally {
    loading.value = false;
  }
});
</script>

<template>
  <p v-if="error" class="err">{{ error }}</p>
  <PageLoading v-else-if="loading" label="Загрузка результатов…" />

  <section v-else class="content-section">
    <h1>
      <router-link class="section-title-link" to="/results">Последние результаты</router-link>
    </h1>
    <p v-if="!latest.length" class="muted">Пока нет опубликованных стартов.</p>
    <div v-else class="start-list">
      <StartRow
        v-for="event in latest"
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
</template>
