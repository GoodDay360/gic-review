import { createRouter, createWebHistory, type RouteLocationNormalized } from 'vue-router'

import { api } from '@/api/client'
import type { Subject } from '@/api/types'
import { useAuthStore } from '@/stores/auth'
import { subjectPagePath, type SubjectPage } from '@/utils/subjectPaths'
import HomeView from '@/views/HomeView.vue'

declare module 'vue-router' {
  interface RouteMeta {
    requiresStaff?: boolean
    /** Content pages: managers and admins (admins have every manager permission). */
    requiresEditor?: boolean
    requiresAdmin?: boolean
    title?: string
  }
}

/**
 * Old `/subjects/<slug>/<page>` links (from before slugs were per category): look the subject
 * up and redirect to its `/categories/<category>/<subject>/<page>` URL. If the slug is unknown,
 * or several categories use it, show the not-found page.
 */
function legacySubjectRedirect(page: SubjectPage) {
  return async (to: RouteLocationNormalized) => {
    const slug = String(to.params.subjectSlug)
    try {
      const subject = await api.get<Subject>(`/subjects/${encodeURIComponent(slug)}`)
      return {
        path: subjectPagePath(subject.category_slug, subject.slug, page),
        query: to.query,
        hash: to.hash,
        replace: true,
      }
    } catch {
      return {
        name: 'not-found',
        params: { pathMatch: to.path.slice(1).split('/') },
        query: to.query,
        hash: to.hash,
      }
    }
  }
}

/** Where the dashboard starts for the current role. */
function dashboardHome() {
  return '/admin/quizzes'
}

const router = createRouter({
  history: createWebHistory(import.meta.env.BASE_URL),
  // Opening / closing a subject's modal only changes the URL: keep the scroll position.
  scrollBehavior: (to, from) =>
    to.name === 'category' &&
    from.name === 'category' &&
    to.params.categorySlug === from.params.categorySlug
      ? false
      : { top: 0 },
  routes: [
    { path: '/', name: 'home', component: HomeView },
    {
      // With a subject slug, that subject's activity modal is open (shareable link).
      path: '/categories/:categorySlug/:subjectSlug?',
      name: 'category',
      component: () => import('@/views/CategoryView.vue'),
      props: true,
      meta: { title: 'Subjects' },
    },
    {
      path: '/categories/:categorySlug/:subjectSlug/review',
      name: 'review',
      component: () => import('@/views/ReviewView.vue'),
      props: true,
      meta: { title: 'Interactive Review' },
    },
    {
      path: '/categories/:categorySlug/:subjectSlug/quizzes',
      name: 'quizzes',
      component: () => import('@/views/QuizListView.vue'),
      props: true,
      meta: { title: 'Quizzes' },
    },
    {
      path: '/categories/:categorySlug/:subjectSlug/videos',
      name: 'videos',
      component: () => import('@/views/VideosView.vue'),
      props: true,
      meta: { title: 'Videos' },
    },
    // Old links: redirect to the per-category URLs above.
    {
      path: '/subjects/:subjectSlug/review',
      component: () => import('@/views/NotFoundView.vue'),
      beforeEnter: legacySubjectRedirect('review'),
    },
    {
      path: '/subjects/:subjectSlug/quizzes',
      component: () => import('@/views/NotFoundView.vue'),
      beforeEnter: legacySubjectRedirect('quizzes'),
    },
    {
      path: '/quizzes/:quizId/play',
      name: 'play',
      component: () => import('@/views/QuizPlayView.vue'),
      props: (route: RouteLocationNormalized) => ({
        quizId: route.params.quizId,
        mode: typeof route.query.mode === 'string' ? route.query.mode : undefined,
      }),
      meta: { title: 'Play' },
    },
    {
      path: '/login',
      name: 'login',
      component: () => import('@/views/LoginView.vue'),
      meta: { title: 'Staff login' },
    },
    {
      path: '/admin',
      component: () => import('@/views/admin/AdminLayout.vue'),
      meta: { requiresStaff: true },
      children: [
        { path: '', name: 'admin-home', redirect: () => dashboardHome() },
        {
          path: 'quizzes',
          name: 'admin-quizzes',
          component: () => import('@/views/admin/AdminQuizzesView.vue'),
          meta: { requiresEditor: true, title: 'Quizzes' },
        },
        {
          path: 'quizzes/:id',
          name: 'admin-quiz-edit',
          component: () => import('@/views/admin/AdminQuizEditView.vue'),
          props: true,
          meta: { requiresEditor: true, title: 'Edit quiz' },
        },
        {
          path: 'import',
          name: 'admin-import',
          component: () => import('@/views/admin/AdminImportView.vue'),
          meta: { requiresEditor: true, title: 'Bulk import' },
        },
        {
          path: 'reviews',
          name: 'admin-reviews',
          component: () => import('@/views/admin/AdminReviewsView.vue'),
          meta: { requiresEditor: true, title: 'Interactive reviews' },
        },
        {
          path: 'videos',
          name: 'admin-videos',
          component: () => import('@/views/admin/AdminVideosView.vue'),
          meta: { requiresEditor: true, title: 'Videos' },
        },
        {
          path: 'api-key',
          name: 'manager-api-key',
          component: () => import('@/views/admin/ManagerApiKeyView.vue'),
          meta: { requiresEditor: true, title: 'API key' },
        },
        {
          path: 'account',
          name: 'admin-account',
          component: () => import('@/views/admin/AccountView.vue'),
          meta: { title: 'My account' },
        },
        {
          path: 'api-keys',
          name: 'admin-api-keys',
          component: () => import('@/views/admin/AdminApiKeysView.vue'),
          meta: { requiresAdmin: true, title: 'API keys' },
        },
        {
          path: 'users',
          name: 'admin-users',
          component: () => import('@/views/admin/AdminUsersView.vue'),
          meta: { requiresAdmin: true, title: 'Managers' },
        },
        {
          path: 'categories',
          name: 'admin-categories',
          component: () => import('@/views/admin/AdminCategoriesView.vue'),
          meta: { requiresEditor: true, title: 'Categories' },
        },
        {
          path: 'subjects',
          name: 'admin-subjects',
          component: () => import('@/views/admin/AdminSubjectsView.vue'),
          meta: { requiresEditor: true, title: 'Subjects' },
        },
      ],
    },
    {
      path: '/:pathMatch(.*)*',
      name: 'not-found',
      component: () => import('@/views/NotFoundView.vue'),
    },
  ],
})

// Frontend guards only hide pages; the backend enforces the same rules on every request.
router.beforeEach(async (to) => {
  const auth = useAuthStore()
  if (to.matched.some((r) => r.meta.requiresStaff || r.meta.requiresAdmin) || to.name === 'login') {
    await auth.fetchMe()
  }
  if (to.name === 'login' && auth.isStaff) return '/admin'
  if (to.matched.some((r) => r.meta.requiresStaff) && !auth.isStaff) {
    return { name: 'login', query: { redirect: to.fullPath } }
  }
  if (to.matched.some((r) => r.meta.requiresAdmin) && !auth.isAdmin) return dashboardHome()
  if (to.matched.some((r) => r.meta.requiresEditor) && !auth.isStaff) return { name: 'login' }
})

router.afterEach((to) => {
  const name = import.meta.env.VITE_APP_NAME || 'GIC Review'
  document.title = to.meta.title ? `${to.meta.title} · ${name}` : name
})

export default router
