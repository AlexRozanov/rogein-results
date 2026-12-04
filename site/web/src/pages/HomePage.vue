<script setup lang="ts">
import { computed, onMounted, ref } from "vue";
import { formatDateRu, richTextHtml } from "../bulletin";
import { sportKindLabel } from "../content/site";
import PageLoading from "../components/PageLoading.vue";
import StartGallery, { type StartPhoto } from "../components/StartGallery.vue";
import StartRow from "../components/StartRow.vue";
import { dateParts } from "../startDate";

type CalendarItem = {
  slug: string;
  title: string;
  competition_date: string | null;
  sport_kind: string;
  summary: string;
  href: string;
  cover_url: string | null;
  registration_url: string | null;
};

type EventListItem = {
  slug: string;
  title: string;
  competition_date: string | null;
  sport_kind: string;
  participant_count: number;
};

const upcoming = ref<CalendarItem[]>([]);
const photos = ref<StartPhoto[]>([]);
const latest = ref<EventListItem[]>([]);
const error = ref("");
const loading = ref(true);

const hero = computed(() => upcoming.value[0] ?? null);
const nextStarts = computed(() => upcoming.value.slice(1, 5));

onMounted(async () => {
  loading.value = true;
  try {
    const [calendarRes, eventsRes] = await Promise.all([
      fetch("/api/calendar?period=upcoming"),
      fetch("/api/events?per_page=3"),
    ]);
    if (!calendarRes.ok) throw new Error(await calendarRes.text());
    if (!eventsRes.ok) throw new Error(await eventsRes.text());
    upcoming.value = (await calendarRes.json()) as CalendarItem[];
    const page = await eventsRes.json();
    latest.value = page.items ?? [];
    const first = upcoming.value[0];
    if (first) {
      const detail = await fetch(`/api/upcoming/${encodeURIComponent(first.slug)}`);
      if (detail.ok) {
        const data = (await detail.json()) as { photos?: StartPhoto[] };
        photos.value = data.photos ?? [];
      }
    }
  } catch (e) {
    error.value = String(e);
  } finally {
    loading.value = false;
  }
});
</script>

<template>
  <p v-if="error" class="err">{{ error }}</p>
  <PageLoading v-else-if="loading" label="Загрузка…" />
  <template v-else>
    <section v-if="hero" class="home-hero" :class="{ 'has-photos': photos.length }">
      <StartGallery v-if="photos.length" bare hero :photos="photos" />
      <div v-else class="home-hero-date">
        <span class="home-hero-day">{{ dateParts(hero.competition_date).day }}</span>
        <span>{{ dateParts(hero.competition_date).rest }}</span>
      </div>
      <div class="home-hero-copy">
        <p class="home-hero-kicker">Ближайший старт</p>
        <p class="kind-pill">{{ sportKindLabel(hero.sport_kind) }}</p>
        <h1>
          <router-link :to="hero.href">{{ hero.title }}</router-link>
        </h1>
        <p v-if="hero.competition_date" class="home-hero-when">
          {{ formatDateRu(hero.competition_date) }}
        </p>
        <div
          v-if="hero.summary"
          class="home-hero-summary"
          v-html="richTextHtml(hero.summary)"
        />
        <div class="home-hero-actions">
          <router-link class="btn btn-primary" :to="hero.href">Подробнее</router-link>
          <a
            v-if="hero.registration_url"
            class="btn"
            :href="hero.registration_url"
            target="_blank"
            rel="noreferrer"
          >Регистрация</a>
        </div>
      </div>
    </section>

    <section v-if="nextStarts.length" class="home-next">
      <h2>Следующие старты</h2>
      <router-link class="home-more" to="/calendar">Смотреть все старты</router-link>
      <div class="home-tiles">
        <router-link
          v-for="item in nextStarts"
          :key="item.slug"
          class="home-tile"
          :to="item.href"
        >
          <img v-if="item.cover_url" :src="item.cover_url" alt="" />
          <span v-else class="home-tile-fallback">
            <span class="home-tile-day">{{ dateParts(item.competition_date).day }}</span>
            <span>{{ dateParts(item.competition_date).rest }}</span>
          </span>
          <span class="home-tile-copy">
            <span class="kind-pill">{{ sportKindLabel(item.sport_kind) }}</span>
            <span class="home-tile-title">{{ item.title }}</span>
            <span v-if="item.competition_date" class="muted">{{ formatDateRu(item.competition_date) }}</span>
          </span>
        </router-link>
      </div>
    </section>
    <p v-else-if="hero" class="home-more-row">
      <router-link class="home-more" to="/calendar">Смотреть все старты</router-link>
    </p>

    <section class="content-section">
      <h2>
        <router-link class="section-title-link" to="/results">Последние результаты</router-link>
      </h2>
      <p v-if="!latest.length" class="muted">Пока нет опубликованных стартов.</p>
      <div v-else class="start-list">
        <StartRow
          v-for="event in latest"
          :key="event.slug"
          :to="`/events/${event.slug}`"
          :title="event.title"
          :date="event.competition_date"
          :sport-kind="event.sport_kind"
          :meta="`участников ${event.participant_count}`"
        />
      </div>
    </section>
  </template>
</template>
