<script setup lang="ts">
import { computed, ref, watch } from "vue";
import IconActionButton from "./IconActionButton.vue";
import DateInput from "./DateInput.vue";

export type SportKind = "rogaine" | "orient" | "marking";
export type PunchingSystem = "sfr" | "sportiduino";

type NativeSettings = {
  control_minutes: number;
  penalty_per_minute: number;
  dq_minutes: number;
  finish_cp: number;
  start_mode: "station" | "time";
  start_cp: number | null;
  competition_date: string;
  competition_start_time: string;
  sport_kind: SportKind;
  cp_penalty_minutes?: number[];
  punching_system?: PunchingSystem;
};

const props = defineProps<{
  settings: NativeSettings | null;
  busy: boolean;
}>();

const emit = defineEmits<{
  save: [payload: NativeSettings];
  requestSportKind: [kind: SportKind];
}>();

const form = ref<NativeSettings>({
  control_minutes: 240,
  penalty_per_minute: 1,
  dq_minutes: 15,
  finish_cp: 240,
  start_mode: "station",
  start_cp: 241,
  competition_date: "",
  competition_start_time: "",
  sport_kind: "rogaine",
  cp_penalty_minutes: [],
  punching_system: "sfr",
});

const isOrient = computed(() => form.value.sport_kind !== "rogaine");
const isMarking = computed(() => form.value.sport_kind === "marking");
const penaltyPresets = [1, 2, 3];
const penaltyCustom = ref("");
const extraPenalties = computed(() =>
  (form.value.cp_penalty_minutes ?? []).filter((n) => !penaltyPresets.includes(n)),
);
const isStationMode = computed(() => form.value.start_mode === "station");
const isTimeMode = computed(() => form.value.start_mode === "time");

watch(
  () => props.settings,
  (next) => {
    if (next) {
      form.value = {
        ...next,
        start_mode: next.start_mode === "time" ? "time" : "station",
        start_cp: next.start_cp ?? null,
        sport_kind:
          next.sport_kind === "orient" || next.sport_kind === "marking" || next.sport_kind === "rogaine"
            ? next.sport_kind
            : "rogaine",
        cp_penalty_minutes: Array.isArray(next.cp_penalty_minutes) ? [...next.cp_penalty_minutes] : [],
        punching_system: next.punching_system === "sportiduino" ? "sportiduino" : "sfr",
        competition_start_time: toTimeInputValue(next.competition_start_time),
      };
    }
  },
  { immediate: true },
);

function toTimeInputValue(raw: string) {
  const value = String(raw || "").trim();
  if (!value) return "";
  if (/^\d{2}:\d{2}(:\d{2})?$/.test(value)) return value.slice(0, 8);
  return value;
}

function onStartCpInput(event: Event) {
  const raw = (event.target as HTMLInputElement).value;
  form.value.start_cp = raw === "" ? null : Number(raw);
}

function requestKind(kind: SportKind) {
  if (kind === form.value.sport_kind) return;
  emit("requestSportKind", kind);
}

function requestPunching(system: PunchingSystem) {
  const prev = form.value.punching_system === "sportiduino" ? "sportiduino" : "sfr";
  if (system === prev) return;
  const start = form.value.start_cp ?? 0;
  const finish = form.value.finish_cp;
  const oldStart = prev === "sportiduino" ? 240 : 241;
  const oldFinish = prev === "sportiduino" ? 245 : 240;
  if (start === oldStart && finish === oldFinish) {
    form.value.start_cp = system === "sportiduino" ? 240 : 241;
    form.value.finish_cp = system === "sportiduino" ? 245 : 240;
  }
  form.value.punching_system = system;
}

function togglePenalty(min: number) {
  const current = form.value.cp_penalty_minutes ?? [];
  form.value.cp_penalty_minutes = current.includes(min)
    ? current.filter((n) => n !== min)
    : [...current, min].sort((a, b) => a - b);
}

function addPenaltyCustom() {
  const n = Number(String(penaltyCustom.value || "").trim());
  if (!Number.isInteger(n) || n < 1 || n > 99) return;
  const current = form.value.cp_penalty_minutes ?? [];
  if (!current.includes(n)) {
    form.value.cp_penalty_minutes = [...current, n].sort((a, b) => a - b);
  }
  penaltyCustom.value = "";
}

function submit() {
  emit("save", {
    ...form.value,
    start_cp: form.value.start_cp && form.value.start_cp > 0 ? Number(form.value.start_cp) : null,
    competition_date: String(form.value.competition_date || "").trim(),
    competition_start_time: String(form.value.competition_start_time || "").trim(),
    sport_kind: form.value.sport_kind,
    cp_penalty_minutes: isMarking.value ? [...(form.value.cp_penalty_minutes ?? [])] : [],
    punching_system: form.value.punching_system === "sportiduino" ? "sportiduino" : "sfr",
    start_mode: isOrient.value ? "station" : form.value.start_mode,
  });
}
</script>

<template>
  <p v-if="settings" class="subtitle">
    Вид:
    {{
      settings.sport_kind === "marking"
        ? "маркировка"
        : settings.sport_kind === "orient"
          ? "заданное направление"
          : "рогейн"
    }},
    {{ settings.punching_system === "sportiduino" ? "Sportiduino" : "SFR" }},
    старт КП {{ settings.start_cp ?? "—" }},
    финиш {{ settings.finish_cp }},
    контроль {{ settings.control_minutes }} мин,
    дата {{ settings.competition_date || "—" }}.
  </p>

  <div class="sport-kind-row">
    <button
      type="button"
      class="sport-kind-btn"
      :class="{ active: form.sport_kind === 'rogaine' }"
      :disabled="busy"
      @click="requestKind('rogaine')"
    >
      Рогейн
    </button>
    <button
      type="button"
      class="sport-kind-btn"
      :class="{ active: form.sport_kind === 'orient' }"
      :disabled="busy"
      @click="requestKind('orient')"
    >
      Заданное направление
    </button>
    <button
      type="button"
      class="sport-kind-btn"
      :class="{ active: form.sport_kind === 'marking' }"
      :disabled="busy"
      @click="requestKind('marking')"
    >
      Маркировка
    </button>
  </div>
  <div v-if="isMarking" class="native-settings">
    <p class="subtitle">Штрафные минуты на КП. Судья ставит их в карточке участника. Старт и финиш без штрафа. 1, 2 и 3 — кнопками, другое число — в поле.</p>
    <div class="penalty-min-row">
      <button
        v-for="min in penaltyPresets"
        :key="min"
        type="button"
        class="penalty-min-btn"
        :class="{ active: (form.cp_penalty_minutes ?? []).includes(min) }"
        :disabled="busy"
        @click="togglePenalty(min)"
      >
        {{ min }}
      </button>
      <button
        v-for="min in extraPenalties"
        :key="'extra-' + min"
        type="button"
        class="penalty-min-btn active"
        :disabled="busy"
        @click="togglePenalty(min)"
      >
        {{ min }}
      </button>
      <label class="penalty-min-custom">
        Другие:
        <input
          v-model="penaltyCustom"
          type="number"
          min="1"
          max="99"
          :disabled="busy"
          @keydown.enter.prevent="addPenaltyCustom"
        />
      </label>
      <button
        type="button"
        class="penalty-min-btn"
        :disabled="busy"
        @click="addPenaltyCustom"
      >
        Добавить
      </button>
    </div>
  </div>

  <div class="sport-kind-row">
    <button
      type="button"
      class="sport-kind-btn"
      :class="{ active: form.punching_system !== 'sportiduino' }"
      :disabled="busy"
      @click="requestPunching('sfr')"
    >
      SFR
    </button>
    <button
      type="button"
      class="sport-kind-btn"
      :class="{ active: form.punching_system === 'sportiduino' }"
      :disabled="busy"
      @click="requestPunching('sportiduino')"
    >
      Sportiduino
    </button>
  </div>
  <p class="subtitle">
    {{
      form.punching_system === "sportiduino"
        ? "Sportiduino: заводские номера — старт 240, финиш 245. Номер чипа в протоколе можно задать отдельно."
        : "SFR: заводские номера — старт 241, финиш 240. Номер чипа совпадает со стартовым номером."
    }}
  </p>

  <div class="native-settings">
    <template v-if="!isOrient">
      <label>
        Тип старта:
        <select v-model="form.start_mode">
          <option value="station">Старт по станции</option>
          <option value="time">Старт по времени</option>
        </select>
      </label>
    </template>
    <label>
      Стартовая станция (КП){{ isOrient || isStationMode ? " *" : "" }}:
      <input
        :value="form.start_cp ?? ''"
        type="number"
        min="1"
        :placeholder="isOrient || isStationMode ? 'обязательно' : 'опционально'"
        @input="onStartCpInput"
      />
    </label>
    <label>
      Дата соревнования{{ isTimeMode ? " *" : "" }}:
      <DateInput v-model="form.competition_date" :disabled="busy" />
    </label>
    <label v-if="!isOrient">
      Стартовое время{{ isTimeMode ? " *" : "" }}:
      <input v-model="form.competition_start_time" type="time" step="1" />
    </label>
    <label>
      {{ isOrient ? "Контрольное время (мин)" : "Контроль (мин)" }}:
      <input v-model.number="form.control_minutes" type="number" min="1" />
    </label>
    <label v-if="!isOrient">
      Штраф/мин:
      <input v-model.number="form.penalty_per_minute" type="number" min="0" />
    </label>
    <label v-if="!isOrient">
      DQ после (мин):
      <input v-model.number="form.dq_minutes" type="number" min="0" />
    </label>
    <label>
      Финиш КП:
      <input v-model.number="form.finish_cp" type="number" min="1" />
    </label>
    <IconActionButton
      variant="save"
      label="Сохранить настройки"
      :disabled="busy"
      @click="submit"
    />
  </div>
  <p class="subtitle">
    <template v-if="isOrient">
      Время считается от первой отметки старта до последней отметки финиша.
      КП внутри должны идти в порядке дистанции; лишние отметки между ними допустимы.
      Превышение контрольного времени — дисквалификация.
    </template>
    <template v-else>
      При указанной стартовой станции КП до первой отметки на ней не учитываются.
      «По станции» — время с первой отметки стартовой станции.
      «По времени» — время со стартового времени (дата + время).
    </template>
  </p>
</template>
