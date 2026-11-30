/**
 * Subject slugs are only unique inside a category, so every subject link carries both slugs:
 * `/categories/<category>/<subject>/review` (app) and `/categories/<category>/subjects/<subject>` (API).
 */
const enc = encodeURIComponent

export type SubjectPage = 'review' | 'quizzes' | 'videos'

/** App route of a category's subject list (with `subjectSlug`, its activity modal open). */
export function categoryPath(categorySlug: string, subjectSlug?: string) {
  const base = `/categories/${enc(categorySlug)}`
  return subjectSlug ? `${base}/${enc(subjectSlug)}` : base
}

/** App route of a subject page. */
export function subjectPagePath(categorySlug: string, subjectSlug: string, page: SubjectPage) {
  return `/categories/${enc(categorySlug)}/${enc(subjectSlug)}/${page}`
}

/** API path of a subject (append `/reviews`, `/quizzes` or `/videos`). */
export function subjectApiPath(categorySlug: string, subjectSlug: string) {
  return `/categories/${enc(categorySlug)}/subjects/${enc(subjectSlug)}`
}
