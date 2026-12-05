import type { RouteLocationNormalized } from "vue-router";
import { formatDateRu } from "./bulletin";

export const HOME_TITLE = "СК Малахит — рогейны и ориентирование";
const FALLBACK_TITLE = "СК Малахит";

export function brandedTitle(name: string): string {
  const clean = name.replace(/\s+/g, " ").trim();
  if (!clean) return FALLBACK_TITLE;
  return `${clean} — СК Малахит`;
}

function containsText(title: string, piece: string): boolean {
  const needle = piece.trim().toLocaleLowerCase("ru");
  if (!needle) return true;
  return title.toLocaleLowerCase("ru").includes(needle);
}

function sportWord(kind: string | null | undefined): string {
  if (kind === "orient") return "ориентирование";
  if (kind === "rogaine") return "рогейн";
  return "";
}

export function eventTabHead(
  title: string,
  dateIso: string | null | undefined,
  sportKind?: string | null,
): string {
  const name = title.trim();
  const parts = [name];
  const date = formatDateRu(dateIso);
  if (date && !containsText(name, date)) parts.push(date);
  const kind = sportWord(sportKind);
  if (kind && !containsText(name, kind)) parts.push(kind);
  return parts.filter(Boolean).join(", ");
}

export function startTabTitle(
  title: string,
  dateIso: string | null | undefined,
  sportKind?: string | null,
): string {
  return brandedTitle(eventTabHead(title, dateIso, sportKind));
}

export function personTabTitle(
  name: string,
  eventTitle: string,
  dateIso?: string | null,
  sportKind?: string | null,
): string {
  const event = eventTabHead(eventTitle, dateIso, sportKind);
  return brandedTitle([name.trim(), event].filter(Boolean).join(" — "));
}

const SOON_TITLES: Record<string, string> = {
  rogaine: "Рогейн",
  orient: "Ориентирование",
  club: "Клуб",
  calendar: "Календарь",
};

export function titleForRoute(to: RouteLocationNormalized): string | null {
  const path = to.path;
  if (path === "/") return HOME_TITLE;
  if (path === "/calendar") return brandedTitle("Календарь");
  if (path === "/results" || path === "/events") return brandedTitle("Результаты");
  if (path === "/privacy") return brandedTitle("Политика обработки персональных данных");
  if (path === "/terms") return brandedTitle("Пользовательское соглашение");
  if (path === "/soon" || path.startsWith("/soon/")) {
    const section = String(to.params.section ?? "");
    return brandedTitle(SOON_TITLES[section] ?? "Этот раздел");
  }
  if (path === "/admin/login") return brandedTitle("Вход организатора");
  if (path === "/admin/forgot") return brandedTitle("Сброс пароля");
  if (path.startsWith("/admin/invite/")) return brandedTitle("Установка пароля");
  if (path.startsWith("/admin/reset/")) return brandedTitle("Новый пароль");
  if (path === "/admin") return brandedTitle("Организатор");
  if (path === "/admin/calendar") return brandedTitle("Календарь");
  if (path === "/admin/calendar/new") return brandedTitle("Новый старт");
  if (/^\/admin\/calendar\/[^/]+$/.test(path)) return brandedTitle("Старт");
  if (path === "/admin/users") return brandedTitle("Сотрудники");
  if (path === "/admin/app") return brandedTitle("SFR Reader");
  if (path === "/admin/help" || path.startsWith("/admin/help/")) return brandedTitle("Справка");
  if (path === "/admin/live") return brandedTitle("Online / live");
  if (path === "/admin/password") return brandedTitle("Смена пароля");
  if (path.startsWith("/admin/")) return brandedTitle("Админка");
  return null;
}

let navId = 0;
let settledNav = -1;
let referer = "";
let sendHit: ((url: string, title: string, referer: string) => void) | null = null;

export function registerPageHit(fn: (url: string, title: string, referer: string) => void) {
  sendHit = fn;
}

function isAdmin(path: string): boolean {
  return path === "/admin" || path.startsWith("/admin/");
}

function commitTitle(title: string) {
  document.title = title;
  if (settledNav === navId) return;
  settledNav = navId;
  const path = window.location.pathname;
  if (isAdmin(path)) return;
  const url = `${path}${window.location.search}${window.location.hash}`;
  sendHit?.(url, title, referer);
}

export function beginNavigation(to: RouteLocationNormalized, fromUrl: string) {
  navId += 1;
  referer = fromUrl;
  const known = titleForRoute(to);
  if (known) {
    commitTitle(known);
    return;
  }
  document.title = FALLBACK_TITLE;
}

export function settlePageTitle(title: string) {
  commitTitle(title.trim() || FALLBACK_TITLE);
}
