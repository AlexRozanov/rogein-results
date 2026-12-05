<script setup lang="ts">
import { onMounted, ref } from "vue";
import { useRoute } from "vue-router";
import {
  coerceBulletin,
  formatDateRu,
  richTextHtml,
  type Bulletin,
  type UpcomingBulletin,
} from "../bulletin";
import { sportKindLabel } from "../content/site";
import BulletinView from "../components/BulletinView.vue";
import PageLoading from "../components/PageLoading.vue";
import StartGallery, { type StartPhoto } from "../components/StartGallery.vue";
import { settlePageTitle, startPageDescription, startTabTitle } from "../pageTitle";
import { isPastDate } from "../startDate";

const route = useRoute();
const item = ref<(UpcomingBulletin & { photos?: StartPhoto[] }) | null>(null);
const bulletin = ref<Bulletin | null>(null);
const error = ref("");
const loading = ref(true);

onMounted(async () => {
  loading.value = true;
  try {
    const slug = String(route.params.slug);
    const res = await fetch(`/api/upcoming/${encodeURIComponent(slug)}`);
    if (res.status === 404) {
      error.value = "Старт не найден";
      return;
    }
    if (!res.ok) throw new Error(await res.text());
    const data = (await res.json()) as UpcomingBulletin & { photos?: StartPhoto[] };
    item.value = data;
    bulletin.value = data.bulletin_ready ? coerceBulletin(data.bulletin) : null;
  } catch (e) {
    error.value = String(e);
  } finally {
    loading.value = false;
    if (item.value) {
      settlePageTitle(
        startTabTitle(item.value.title, item.value.competition_date, item.value.sport_kind),
        startPageDescription({
          title: item.value.title,
          summary: item.value.summary,
          dateIso: item.value.competition_date,
          district: bulletin.value?.district,
          venue: bulletin.value?.venue,
          sportKind: item.value.sport_kind,
        }),
      );
    } else {
      settlePageTitle("СК Малахит");
    }
  }
});
</script>

<template>
  <p v-if="error" class="err">{{ error }}</p>
  <PageLoading v-else-if="loading" label="Загрузка бюллетеня…" />
  <template v-else-if="item">
    <template v-if="bulletin">
      <BulletinView
        v-model="bulletin"
        :title="item.title"
        :date="item.competition_date"
        :slug="item.slug"
        :protocol-missing="isPastDate(item.competition_date)"
      >
        <StartGallery :photos="item.photos ?? []" />
      </BulletinView>
    </template>
    <section v-else class="bulletin-pending">
      <p class="kind-pill">{{ sportKindLabel(item.sport_kind) }}</p>
      <h1>{{ item.title }}</h1>
      <p class="pending-meta">
        <span>{{ formatDateRu(item.competition_date) || "дата уточняется" }}</span>
        <span v-if="isPastDate(item.competition_date)" class="start-meta is-wait">Протокола ещё нет</span>
      </p>
      <div
        v-if="item.summary"
        class="calendar-summary"
        v-html="richTextHtml(item.summary)"
      />
      <p v-if="!isPastDate(item.competition_date)" class="bulletin-pending-note">
        Информационный бюллетень появится ближе к старту.
      </p>
      <StartGallery :photos="item.photos ?? []" />
      <p class="back-link">
        <router-link to="/calendar">← К календарю</router-link>
      </p>
    </section>
  </template>
</template>
