import type { RouteLocationNormalized } from "vue-router";
import { formatDateRu } from "./bulletin";

export const HOME_TITLE = "СК Малахит — рогейны и ориентирование";
export const HOME_DESCRIPTION =
  "Календарь рогейнов и тренировочных стартов по спортивному ориентированию клуба «Малахит». Ближайший старт, запись и протоколы результатов.";
const FALLBACK_TITLE = "СК Малахит";
const DESCRIPTION_LIMIT = 180;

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
  if (kind === "marking") return "маркировка";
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

export function plainText(value: string | null | undefined): string {
  const raw = value ?? "";
  if (!raw.trim()) return "";
  if (typeof DOMParser !== "undefined" && /[<&]/.test(raw)) {
    const doc = new DOMParser().parseFromString(raw, "text/html");
    return (doc.body.textContent || "").replace(/\s+/g, " ").trim();
  }
  return raw.replace(/\s+/g, " ").trim();
}

function clipTo(text: string, max: number): string {
  const clean = text.replace(/\s+/g, " ").trim();
  if (clean.length <= max) return clean;
  const cut = clean.slice(0, Math.max(0, max - 1));
  const space = cut.lastIndexOf(" ");
  const shortened = (space > 40 ? cut.slice(0, space) : cut).replace(/[.,;:\s]+$/, "");
  return `${shortened}…`;
}

export function clipDescription(text: string): string {
  return clipTo(text, DESCRIPTION_LIMIT);
}

function participantsPhrase(count: number): string {
  const mod100 = Math.abs(count) % 100;
  const mod10 = mod100 % 10;
  if (mod100 > 10 && mod100 < 20) return `${count} участников`;
  if (mod10 === 1) return `${count} участник`;
  if (mod10 >= 2 && mod10 <= 4) return `${count} участника`;
  return `${count} участников`;
}

export function startPageDescription(options: {
  title?: string;
  summary?: string | null;
  dateIso?: string | null;
  district?: string | null;
  venue?: string | null;
  sportKind?: string | null;
}): string {
  const summary = plainText(options.summary);
  const head = summary || (options.title || "").trim();
  const date = formatDateRu(options.dateIso);
  const place = [options.district?.trim(), options.venue?.trim()].filter(Boolean).join(", ");
  const extra: string[] = [];
  if (date && !containsText(head, date)) extra.push(date);
  if (place && !containsText(`${head} ${extra.join(" ")}`, place)) extra.push(place);
  if (!summary) {
    const kind = sportWord(options.sportKind);
    if (kind && !containsText(`${head} ${extra.join(" ")}`, kind)) extra.push(kind);
  }
  const tail = extra.join(", ");
  const tailText = tail ? ` ${tail}.` : "";
  const room = Math.max(40, DESCRIPTION_LIMIT - tailText.length);
  const clippedHead = clipTo(head, room).replace(/[.\s…]+$/, "");
  return clipTo(`${clippedHead}${tailText}`.trim(), DESCRIPTION_LIMIT);
}

export function protocolDescription(
  title: string,
  dateIso: string | null | undefined,
  participantCount: number,
  sportKind?: string | null,
): string {
  const head = eventTabHead(title, dateIso, sportKind);
  const people = participantCount > 0 ? participantsPhrase(participantCount) : "";
  return clipDescription(people ? `${head}. ${people}.` : `${head}.`);
}

export function personPageDescription(
  name: string,
  eventTitle: string,
  dateIso?: string | null,
  sportKind?: string | null,
): string {
  const event = eventTabHead(eventTitle, dateIso, sportKind);
  return clipDescription(`Результат ${name.trim()} на старте ${event}.`);
}

const SOON_TITLES: Record<string, string> = {
  rogaine: "Рогейн",
  orient: "Ориентирование",
  club: "Клуб",
  calendar: "Календарь",
};

export function descriptionForRoute(to: RouteLocationNormalized): string | null {
  const path = to.path;
  if (path === "/") return HOME_DESCRIPTION;
  if (path === "/calendar") {
    return "Календарь стартов СК Малахит: предстоящие и прошедшие рогейны и тренировки по ориентированию, запись и ссылки на протоколы.";
  }
  if (path === "/results" || path === "/events") {
    return "Протоколы результатов рогейнов и стартов по ориентированию клуба «Малахит».";
  }
  if (path === "/privacy") {
    return "Политика обработки персональных данных сайта спортивного клуба «Малахит».";
  }
  if (path === "/terms") {
    return "Пользовательское соглашение сайта спортивного клуба «Малахит».";
  }
  if (path === "/soon" || path.startsWith("/soon/")) {
    const section = SOON_TITLES[String(to.params.section ?? "")] ?? "Этот раздел";
    return `Раздел «${section}» сайта СК Малахит ещё готовится.`;
  }
  if (isAdmin(path)) return "";
  return null;
}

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

function applyDescription(text: string) {
  let tag = document.querySelector('meta[name="description"]');
  if (!tag) {
    tag = document.createElement("meta");
    tag.setAttribute("name", "description");
    document.head.appendChild(tag);
  }
  tag.setAttribute("content", text.replace(/\s+/g, " ").trim());
}

export function beginNavigation(to: RouteLocationNormalized, fromUrl: string) {
  navId += 1;
  referer = fromUrl;
  const known = titleForRoute(to);
  const description = descriptionForRoute(to);
  if (known) {
    commitTitle(known);
    if (description !== null) applyDescription(description);
    return;
  }
  document.title = FALLBACK_TITLE;
  applyDescription("");
}

export function settlePageTitle(title: string, description?: string) {
  commitTitle(title.trim() || FALLBACK_TITLE);
  if (description !== undefined) applyDescription(description);
}
