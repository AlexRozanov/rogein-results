<script setup lang="ts">
import { computed } from "vue";
import { sportKindLabel } from "../content/site";
import { dateParts } from "../startDate";

const props = defineProps<{
  to: string;
  title: string;
  date: string | null;
  sportKind: string;
  coverUrl?: string | null;
  summaryHtml?: string;
  meta?: string;
  side?: string;
  sideTone?: "go" | "quiet";
  sideHref?: string;
}>();

const parts = computed(() => dateParts(props.date));
</script>

<template>
  <div class="start-row" :class="{ 'has-cover': coverUrl }">
    <router-link class="start-main" :to="to">
      <span class="start-date">
        <span class="start-date-day">{{ parts.day }}</span>
        <span class="start-date-rest">{{ parts.rest }}</span>
      </span>
      <span class="start-copy">
        <span class="kind-pill">{{ sportKindLabel(sportKind) }}</span>
        <h2>{{ title }}</h2>
        <div v-if="summaryHtml" class="calendar-summary" v-html="summaryHtml" />
        <span v-if="meta" class="start-meta muted">{{ meta }}</span>
      </span>
      <img v-if="coverUrl" class="start-cover" :src="coverUrl" alt="" />
      <span v-if="side && !sideHref" class="start-side" :class="`is-${sideTone || 'quiet'}`">{{ side }}</span>
    </router-link>
    <a
      v-if="side && sideHref"
      class="start-side is-go"
      :href="sideHref"
      target="_blank"
      rel="noreferrer"
    >{{ side }}</a>
  </div>
</template>
