import { createApp } from "vue";
import { createRouter, createWebHistory } from "vue-router";
import App from "./App.vue";
import { loadMe, me, meLoaded } from "./auth";
import { beginNavigation, registerPageHit } from "./pageTitle";
import AdminLayout from "./layouts/AdminLayout.vue";
import SiteLayout from "./layouts/SiteLayout.vue";
import AdminHomePage from "./pages/admin/AdminHomePage.vue";
import CalendarEditPage from "./pages/admin/CalendarEditPage.vue";
import CalendarListPage from "./pages/admin/CalendarListPage.vue";
import ChangePasswordPage from "./pages/admin/ChangePasswordPage.vue";
import ForgotPasswordPage from "./pages/admin/ForgotPasswordPage.vue";
import InviteAcceptPage from "./pages/admin/InviteAcceptPage.vue";
import LoginPage from "./pages/admin/LoginPage.vue";
import ResetPasswordPage from "./pages/admin/ResetPasswordPage.vue";
import UsersPage from "./pages/admin/UsersPage.vue";
import BulletinPage from "./pages/BulletinPage.vue";
import CalendarPage from "./pages/CalendarPage.vue";
import AppDownloadPage from "./pages/admin/AppDownloadPage.vue";
import HelpArticlePage from "./pages/admin/HelpArticlePage.vue";
import HelpIndexPage from "./pages/admin/HelpIndexPage.vue";
import LiveSetupPage from "./pages/admin/LiveSetupPage.vue";
import ComingSoonPage from "./pages/ComingSoonPage.vue";
import EventListPage from "./pages/EventListPage.vue";
import EventPage from "./pages/EventPage.vue";
import HomePage from "./pages/HomePage.vue";
import LegalPage from "./pages/LegalPage.vue";
import ParticipantPage from "./pages/ParticipantPage.vue";
import "./style.css";

const router = createRouter({
  history: createWebHistory(),
  scrollBehavior(to) {
    if (to.hash) {
      return { el: to.hash, behavior: "smooth" };
    }
    return { top: 0 };
  },
  routes: [
    {
      path: "/",
      component: SiteLayout,
      children: [
        { path: "", component: HomePage },
        { path: "results", component: EventListPage },
        { path: "calendar", component: CalendarPage },
        { path: "calendar/:slug", component: BulletinPage },
        { path: "soon/calendar", redirect: "/calendar" },
        { path: "soon/:section?", component: ComingSoonPage },
        { path: "events", redirect: "/results" },
        { path: "events/:slug", component: EventPage },
        { path: "events/:slug/p/:sourceId", component: ParticipantPage },
        { path: "live/:slug", component: EventPage },
        { path: "live/:slug/p/:sourceId", component: ParticipantPage },
        { path: "privacy", component: LegalPage, props: { doc: "privacy" } },
        { path: "terms", component: LegalPage, props: { doc: "terms" } },
        { path: "app", redirect: "/admin/app" },
      ],
    },
    { path: "/admin/login", component: LoginPage },
    { path: "/admin/forgot", component: ForgotPasswordPage },
    { path: "/admin/invite/:token", component: InviteAcceptPage },
    { path: "/admin/reset/:token", component: ResetPasswordPage },
    {
      path: "/admin",
      component: AdminLayout,
      meta: { requiresAuth: true },
      children: [
        { path: "", component: AdminHomePage },
        {
          path: "calendar",
          component: CalendarListPage,
          meta: { perm: "events.announce" },
        },
        {
          path: "calendar/new",
          name: "admin-calendar-new",
          component: CalendarEditPage,
          meta: { perm: "events.announce" },
        },
        {
          path: "calendar/:id",
          component: CalendarEditPage,
          meta: { perm: "events.announce" },
        },
        {
          path: "users",
          component: UsersPage,
          meta: { perm: "users.manage" },
        },
        { path: "app", component: AppDownloadPage },
        { path: "help", component: HelpIndexPage },
        { path: "help/:slug", component: HelpArticlePage },
        { path: "live", component: LiveSetupPage },
        { path: "password", component: ChangePasswordPage },
      ],
    },
  ],
});

router.beforeEach(async (to) => {
  if (
    (to.path === "/admin" || to.path.startsWith("/admin/")) &&
    typeof (window as unknown as { ym?: unknown }).ym === "function"
  ) {
    window.location.assign(to.fullPath);
    return false;
  }
  const needsAuth = to.matched.some((record) => record.meta.requiresAuth);
  const isPublicAdmin =
    to.path === "/admin/login" ||
    to.path === "/admin/forgot" ||
    to.path.startsWith("/admin/invite/") ||
    to.path.startsWith("/admin/reset/");
  if (!needsAuth && !isPublicAdmin) {
    return true;
  }
  if (!meLoaded.value) {
    await loadMe();
  }
  if (to.path === "/admin/login" || to.path === "/admin/forgot") {
    if (me.value) {
      return { path: "/admin" };
    }
    return true;
  }
  if (to.path.startsWith("/admin/invite/") || to.path.startsWith("/admin/reset/")) {
    return true;
  }
  if (!me.value) {
    return { path: "/admin/login", query: { next: to.fullPath } };
  }
  const perm = to.matched
    .map((record) => record.meta.perm as string | undefined)
    .find((value) => value);
  if (perm && !me.value.permissions.includes(perm)) {
    return { path: "/admin" };
  }
  return true;
});

const METRIKA_ID = 114900236;
let metrikaReady = false;

function ensureMetrika(): ((...args: unknown[]) => void) | undefined {
  const host = window as unknown as { ym?: (...args: unknown[]) => void };
  if (typeof host.ym === "function") return host.ym;
  const src = `https://mc.yandex.ru/metrika/tag.js?id=${METRIKA_ID}`;
  const queue = function (this: unknown, ...args: unknown[]) {
    const bag = queue as unknown as { a?: unknown[] };
    (bag.a = bag.a || []).push(args);
  } as unknown as (...args: unknown[]) => void;
  host.ym = queue;
  const script = document.createElement("script");
  script.async = true;
  script.src = src;
  const first = document.getElementsByTagName("script")[0];
  first.parentNode?.insertBefore(script, first);
  return host.ym;
}

function initMetrika(ym: (...args: unknown[]) => void, url: string, referrer: string) {
  if (metrikaReady) return;
  metrikaReady = true;
  ym(METRIKA_ID, "init", {
    webvisor: true,
    clickmap: true,
    ecommerce: "dataLayer",
    referrer,
    url,
    accurateTrackBounce: true,
    trackLinks: true,
  });
}

registerPageHit((path, title, referer) => {
  const ym = ensureMetrika();
  if (!ym) return;
  const url = new URL(path, window.location.origin).href;
  if (!metrikaReady) {
    initMetrika(ym, url, referer || document.referrer);
    return;
  }
  ym(METRIKA_ID, "hit", url, { title, referer });
});

document.addEventListener("click", (event) => {
  if (location.pathname === "/admin" || location.pathname.startsWith("/admin/")) return;
  const link = (event.target as Element | null)?.closest?.("a");
  if (!link) return;
  const label = (link.textContent || "").replace(/\s+/g, " ").trim();
  if (label !== "Регистрация") return;
  const href = link.getAttribute("href") || "";
  if (!href.startsWith("http://") && !href.startsWith("https://")) return;
  const ym = ensureMetrika();
  if (!ym) return;
  initMetrika(ym, location.href, document.referrer);
  ym(METRIKA_ID, "reachGoal", "registration");
});

router.afterEach((to, from) => {
  const fromUrl = from.matched.length
    ? new URL(from.fullPath, window.location.origin).href
    : document.referrer;
  beginNavigation(to, fromUrl);
});

createApp(App).use(router).mount("#app");
