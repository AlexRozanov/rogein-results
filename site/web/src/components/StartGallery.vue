<script setup lang="ts">
import { onBeforeUnmount, ref, watch } from "vue";

export type StartPhoto = {
  id: number;
  cover: boolean;
  w640: string;
  w1280: string;
  w1920: string;
};

const props = defineProps<{
  photos: StartPhoto[];
}>();

const open = ref<number | null>(null);

function show(index: number) {
  open.value = index;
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

onBeforeUnmount(() => {
  document.body.style.overflow = "";
  window.removeEventListener("keydown", onKey);
});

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
  <section v-if="photos.length" class="start-gallery" :class="{ 'is-single': photos.length === 1 }">
    <h2>Фотографии</h2>
    <div class="start-gallery-grid">
      <button
        v-for="(photo, index) in photos"
        :key="photo.id"
        type="button"
        @click="show(index)"
      >
        <img
          :src="photo.w640"
          :srcset="`${photo.w640} 640w, ${photo.w1280} 1280w`"
          :sizes="photos.length === 1 ? '(min-width: 900px) 800px, 100vw' : '(min-width: 900px) 400px, 50vw'"
          alt=""
        />
      </button>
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
