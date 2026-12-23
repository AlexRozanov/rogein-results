<script setup lang="ts">
import { ref } from "vue";
import { invoke } from "@tauri-apps/api/core";
import AddToStartProtocolDialog, {
  type AddToStartProtocolDraft,
} from "./AddToStartProtocolDialog.vue";
import IconActionButton from "./IconActionButton.vue";

type NativeResultRow = {
  id: number;
  finish_participant_id?: number | null;
  chip_raw_id?: string | null;
  participant_id: string;
  name: string;
  status: "OK" | "Дисквалификация" | "Ошибка" | "Не стартовал" | "DNF" | "Нет в протоколе";
  format_id: number | null;
  format_name: string;
  team_id?: number | null;
  team_size?: number;
  teammates?: string;
  gender?: string | null;
  age?: number | null;
  has_personal_corrections: boolean;
  has_anomalies: boolean;
  anomaly_count: number;
  points_raw: number;
  penalty_points: number;
  points_final: number;
  elapsed_seconds: number;
  diagnostics_json?: string;
  place?: number | null;
};

type SortBy = "participant_id" | "name" | "points_raw" | "points_final" | "elapsed_seconds" | "place";
type SortDir = "asc" | "desc";
type TeamGroupPos = "none" | "start" | "mid" | "end" | "only";

const props = defineProps<{
  rows: NativeResultRow[];
  sortBy: SortBy;
  sortDir: SortDir;
  busy?: boolean;
  isOrient?: boolean;
}>();
const emit = defineEmits<{
  resultSelected: [resultId: number];
  sortChanged: [sortBy: SortBy];
  status: [message: string];
  protocolUpdated: [];
}>();

const dialogOpen = ref(false);
const dialogDraft = ref<AddToStartProtocolDraft | null>(null);
const punchingSystem = ref<"sfr" | "sportiduino">("sfr");

async function loadPunchingSystem() {
  try {
    const settings = await invoke<{ punching_system?: string }>("get_settings");
    punchingSystem.value = settings.punching_system === "sportiduino" ? "sportiduino" : "sfr";
  } catch {
    punchingSystem.value = "sfr";
  }
}

function fmtHms(totalSeconds: number) {
  const s = Math.max(0, totalSeconds | 0);
  const hh = String(Math.floor(s / 3600)).padStart(2, "0");
  const mm = String(Math.floor((s % 3600) / 60)).padStart(2, "0");
  const ss = String(s % 60).padStart(2, "0");
  return `${hh}:${mm}:${ss}`;
}

function genderText(value: string | null | undefined) {
  const raw = String(value || "").trim();
  return raw || "—";
}

function ageText(value: number | null | undefined) {
  if (value == null || !Number.isFinite(value) || value < 0) return "—";
  return String(value);
}

function sortMark(column: SortBy) {
  if (props.sortBy !== column) return "";
  return props.sortDir === "asc" ? " ▲" : " ▼";
}

function notInStartProtocol(row: NativeResultRow) {
  if (row.status === "Нет в протоколе") return true;
  const diag = String(row.diagnostics_json || "");
  return diag.includes("not_in_start_protocol");
}

function teamGroupPos(row: NativeResultRow, index: number): TeamGroupPos {
  if (row.team_id == null || row.team_id <= 0) return "none";
  const prev = props.rows[index - 1];
  const next = props.rows[index + 1];
  const samePrev = prev != null && prev.team_id === row.team_id;
  const sameNext = next != null && next.team_id === row.team_id;
  if (!samePrev && !sameNext) return "only";
  if (!samePrev && sameNext) return "start";
  if (samePrev && sameNext) return "mid";
  return "end";
}

function isTeamBlockStart(row: NativeResultRow, index: number) {
  const pos = teamGroupPos(row, index);
  return pos === "start" || pos === "only";
}

function hasFinishDump(row: NativeResultRow) {
  return row.finish_participant_id != null && row.finish_participant_id > 0;
}

async function openAddToProtocol(row: NativeResultRow) {
  await loadPunchingSystem();
  dialogDraft.value = {
    participant_id: row.participant_id,
    name: row.name,
    format_id: row.format_id,
  };
  dialogOpen.value = true;
}

async function deleteFinish(row: NativeResultRow) {
  const finishId = row.finish_participant_id;
  if (finishId == null || finishId <= 0) return;
  if (
    !window.confirm(
      `Удалить ${row.participant_id} ${row.name} из финишного протокола?`,
    )
  ) {
    return;
  }
  try {
    await invoke("delete_finish_participant", { finishParticipantId: finishId });
    emit("status", `Участник «${row.name}» удалён из финишного протокола.`);
    emit("protocolUpdated");
  } catch (error) {
    emit("status", `Ошибка удаления: ${String(error)}`);
  }
}

function closeDialog() {
  dialogOpen.value = false;
  dialogDraft.value = null;
}

function onSaved() {
  emit("protocolUpdated");
}
</script>

<template>
  <div class="native-results-wrap">
    <table class="native-results">
      <thead>
        <tr>
          <th v-if="isOrient" class="sortable-col place-col" @click="emit('sortChanged', 'place')">
            Место{{ sortMark("place") }}
          </th>
          <th v-if="!isOrient" class="team-brace-col" title="Группировка команды"></th>
          <th class="sortable-col" @click="emit('sortChanged', 'participant_id')">ID{{ sortMark("participant_id") }}</th>
          <th class="sortable-col" @click="emit('sortChanged', 'name')">Имя{{ sortMark("name") }}</th>
          <th>{{ isOrient ? "Дистанция" : "Формат" }}</th>
          <th v-if="!isOrient">Пол</th>
          <th v-if="!isOrient">Возраст</th>
          <th>Статус</th>
          <th v-if="isOrient" class="sortable-col" @click="emit('sortChanged', 'points_raw')">
            КП{{ sortMark("points_raw") }}
          </th>
          <th v-else class="sortable-col" @click="emit('sortChanged', 'points_raw')">Очки{{ sortMark("points_raw") }}</th>
          <th v-if="!isOrient">Штраф</th>
          <th v-if="!isOrient" class="sortable-col" @click="emit('sortChanged', 'points_final')">Итог{{ sortMark("points_final") }}</th>
          <th class="sortable-col" @click="emit('sortChanged', 'elapsed_seconds')">Время{{ sortMark("elapsed_seconds") }}</th>
          <th>Действие</th>
        </tr>
      </thead>
      <tbody>
        <tr
          v-for="(row, rowIndex) in rows"
          :key="row.id"
          :class="{
            'row-has-anomaly': row.has_anomalies,
            'row-team-block-start': isTeamBlockStart(row, rowIndex),
          }"
        >
          <td v-if="isOrient" class="place-col">{{ row.place ?? "—" }}</td>
          <td v-if="!isOrient" class="team-brace-col" aria-hidden="true">
            <span
              v-if="teamGroupPos(row, rowIndex) !== 'none'"
              class="team-brace"
              :class="`team-brace-${teamGroupPos(row, rowIndex)}`"
            >
              <span class="team-brace-rail"></span>
            </span>
          </td>
          <td>
            <button
              class="participant-id-btn"
              type="button"
              @click="emit('resultSelected', row.id)"
            >
              {{ row.participant_id }}
            </button>
            <span
              v-if="row.has_personal_corrections"
              class="participant-correction-badge"
              title="Есть персональные корректировки"
            >
              ПК
            </span>
            <span
              v-if="row.has_anomalies"
              class="participant-anomaly-badge"
              :title="`Найдено аномалий: ${row.anomaly_count}`"
            >
              А{{ row.anomaly_count }}
            </span>
          </td>
          <td>
            <span class="result-name-cell">
              <span>{{ row.name }}</span>
              <span
                v-if="row.team_id != null && row.team_id > 0"
                class="team-badge"
                :title="`Команда #${row.team_id}`"
              >
                Т{{ row.team_id }}
              </span>
            </span>
          </td>
          <td>{{ row.format_name || "—" }}</td>
          <td v-if="!isOrient">{{ genderText(row.gender) }}</td>
          <td v-if="!isOrient">{{ ageText(row.age) }}</td>
          <td>{{ row.status }}</td>
          <td>{{ row.points_raw }}</td>
          <td v-if="!isOrient">{{ row.penalty_points }}</td>
          <td v-if="!isOrient">{{ row.points_final }}</td>
          <td>{{ fmtHms(row.elapsed_seconds) }}</td>
          <td>
            <button
              v-if="notInStartProtocol(row)"
              type="button"
              :disabled="busy"
              @click="openAddToProtocol(row)"
            >
              Добавить в протокол
            </button>
            <IconActionButton
              v-if="hasFinishDump(row)"
              variant="delete"
              label="Удалить из финишного протокола"
              :disabled="busy"
              @click="deleteFinish(row)"
            />
            <span v-else-if="!notInStartProtocol(row)">—</span>
          </td>
        </tr>
      </tbody>
    </table>

    <AddToStartProtocolDialog
      :open="dialogOpen"
      :busy="busy"
      :initial="dialogDraft"
      :is-orient="isOrient"
      :is-sfr="punchingSystem !== 'sportiduino'"
      title="Добавить в протокол"
      @close="closeDialog"
      @saved="onSaved"
      @status="emit('status', $event)"
    />
  </div>
</template>
