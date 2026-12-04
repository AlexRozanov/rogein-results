<script setup lang="ts">
import { computed, nextTick, onBeforeUnmount, onMounted, ref, watch } from "vue";

export type StartPhoto = {
  id: number;
  cover: boolean;
  w640: string;
  w1280: string;
  w1920: string;
};

const props = withDefaults(
  defineProps<{
    photos: StartPhoto[];
    bare?: boolean;
  }>(),
  { bare: false },
);

const photoSizes = computed(() => {
  const count = props.photos.length;
  if (count <= 1) return "(min-width: 900px) 1200px, 100vw";
  if (count === 2) return "(min-width: 520px) 50vw, 100vw";
  if (count === 3) return "(min-width: 760px) 34vw, (min-width: 520px) 50vw, 100vw";
  return "(min-width: 1040px) 25vw, (min-width: 760px) 34vw, (min-width: 520px) 50vw, 100vw";
});

const open = ref<number | null>(null);
const scroller = ref<HTMLElement | null>(null);
const index = ref(0);
const canScroll = ref(false);
const stops = ref(1);
let resizeObserver: ResizeObserver | null = null;

function show(photoIndex: number) {
  open.value = photoIndex;
}

function close() {
  open.value = null;
}

function step(delta: number) {
  if (open.value == null || !props.photos.length) return;
  open.value = (open.value + delta + props.photos.length) % props.photos.length;
}

function onKey(event: KeyboardEvent) {
  if (open.value == null) return;
  if (event.key === "Escape") close();
  if (event.key === "ArrowRight") step(1);
  if (event.key === "ArrowLeft") step(-1);
}

watch(open, (value) => {
  document.body.style.overflow = value == null ? "" : "hidden";
});

function stepSize(): number {
  const el = scroller.value;
  const item = el?.querySelector<HTMLElement>(".start-gallery-slide");
  if (!el || !item) return 1;
  const gap = parseFloat(getComputedStyle(el).columnGap || getComputedStyle(el).gap) || 0;
  return item.getBoundingClientRect().width + gap;
}

function measure() {
  const el = scroller.value;
  if (!el || !props.photos.length) {
    canScroll.value = false;
    stops.value = 1;
    index.value = 0;
    return;
  }
  const step = stepSize();
  const gap = parseFloat(getComputedStyle(el).columnGap || getComputedStyle(el).gap) || 0;
  const visible = Math.max(1, Math.floor((el.clientWidth + gap * 0.5) / step));
  stops.value = Math.max(1, props.photos.length - visible + 1);
  canScroll.value = el.scrollWidth > el.clientWidth + 2;
  const raw = step > 0 ? Math.round(el.scrollLeft / step) : 0;
  index.value = Math.min(stops.value - 1, Math.max(0, raw));
}

function scrollTo(next: number) {
  const el = scroller.value;
  if (!el) return;
  const target = Math.min(stops.value - 1, Math.max(0, next));
  el.scrollTo({ left: target * stepSize(), behavior: "smooth" });
}

onMounted(async () => {
  await nextTick();
  measure();
  if (scroller.value) {
    resizeObserver = new ResizeObserver(() => measure());
    resizeObserver.observe(scroller.value);
  }
});

onBeforeUnmount(() => {
  resizeObserver?.disconnect();
  document.body.style.overflow = "";
  window.removeEventListener("keydown", onKey);
});

watch(
  () => props.photos.length,
  async () => {
    await nextTick();
    if (scroller.value && !resizeObserver) {
      resizeObserver = new ResizeObserver(() => measure());
      resizeObserver.observe(scroller.value);
    }
    measure();
  },
);

watch(
  open,
  (value) => {
    if (value == null) window.removeEventListener("keydown", onKey);
    else window.addEventListener("keydown", onKey);
  },
  { immediate: true },
);
</script>

<template>
  <section
    v-if="photos.length"
    class="start-gallery"
    :class="{
      'is-single': photos.length === 1,
      'is-bare': bare,
      'is-count-2': photos.length === 2,
      'is-count-3': photos.length === 3,
      'is-count-more': photos.length > 3,
    }"
  >
    <h2 v-if="!bare">Фотографии</h2>
    <div class="start-gallery-frame">
      <button
        v-if="canScroll"
        class="start-gallery-arrow is-prev"
        type="button"
        aria-label="Предыдущие фотографии"
        :disabled="index === 0"
        @click="scrollTo(index - 1)"
      >
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <path d="M14.5 6 8.5 12l6 6" />
        </svg>
      </button>
      <div ref="scroller" class="start-gallery-track" @scroll="measure">
        <button
          v-for="(photo, photoIndex) in photos"
          :key="photo.id"
          class="start-gallery-slide"
          type="button"
          @click="show(photoIndex)"
        >
          <img
            :src="photo.w640"
            :srcset="`${photo.w640} 640w, ${photo.w1280} 1280w`"
            :sizes="photoSizes"
            alt=""
          />
        </button>
      </div>
      <button
        v-if="canScroll"
        class="start-gallery-arrow is-next"
        type="button"
        aria-label="Следующие фотографии"
        :disabled="index >= stops - 1"
        @click="scrollTo(index + 1)"
      >
        <svg viewBox="0 0 24 24" aria-hidden="true">
          <path d="M9.5 6 15.5 12l-6 6" />
        </svg>
      </button>
    </div>
    <div v-if="canScroll" class="start-gallery-dots" role="tablist" aria-label="Фотографии">
      <button
        v-for="dot in stops"
        :key="dot"
        type="button"
        :class="{ 'is-on': dot - 1 === index }"
        :aria-label="`Фотографии, экран ${dot}`"
        @click="scrollTo(dot - 1)"
      />
    </div>
  </section>
  <Teleport to="body">
    <div v-if="open != null" class="lightbox" @click.self="close">
      <button class="lightbox-close" type="button" aria-label="Закрыть" @click="close">×</button>
      <button
        v-if="photos.length > 1"
        class="lightbox-nav is-prev"
        type="button"
        aria-label="Предыдущая"
        @click="step(-1)"
      >
        ‹
      </button>
      <img :src="photos[open].w1280" alt="" />
      <button
        v-if="photos.length > 1"
        class="lightbox-nav is-next"
        type="button"
        aria-label="Следующая"
        @click="step(1)"
      >
        ›
      </button>
    </div>
  </Teleport>
</template>
