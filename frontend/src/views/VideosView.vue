<script setup lang="ts">
/**
 * A subject's videos (hosted on YouTube). The list opens a player for `?v=<id>`, so a
 * video has its own shareable link. Only YouTube embed URLs are ever put in the iframe.
 */
import { computed, onMounted, ref, watch } from 'vue'
import { useRoute, useRouter } from 'vue-router'

import { api, errorMessage } from '@/api/client'
import type { Page, Subject, Video, VideoLanguage } from '@/api/types'
import EmptyState from '@/components/EmptyState.vue'
import InfiniteScrollSentinel from '@/components/InfiniteScrollSentinel.vue'
import SearchBar from '@/components/SearchBar.vue'
import SkeletonBlock from '@/components/SkeletonBlock.vue'
import { useAsync } from '@/composables/useAsync'
import { useInfiniteSearch } from '@/composables/useInfiniteSearch'
import { useVideoResume } from '@/composables/videoResume'
import { getFinishedVideos, setVideoFinished } from '@/utils/finishedVideos'
import { subjectApiPath } from '@/utils/subjectPaths'
import { getVideoPosition } from '@/utils/videoPositions'

const props = defineProps<{ categorySlug: string; subjectSlug: string }>()
const apiPath = computed(() => subjectApiPath(props.categorySlug, props.subjectSlug))
const route = useRoute()
const router = useRouter()
const directVideo = ref<Video | null>(null)
const directVideoError = ref<string | null>(null)
/** Every video language (with this subject's video count), and the one picked (0: all). */
const languages = ref<VideoLanguage[]>([])
const languageId = ref(0)
const languageItems = computed(() => [
  { title: 'All languages', value: 0 },
  ...languages.value.map((l) => ({ title: `${l.name} (${l.video_count})`, value: l.id })),
])
/** Clearing the dropdown means all languages. */
function pickLanguage(id: number | null) {
  languageId.value = id ?? 0
}

const {
  data: subject,
  loading,
  error,
  run,
} = useAsync(() => api.get<Subject>(apiPath.value), null as Subject | null)
const {
  search,
  items: videos,
  loading: videosLoading,
  loadingMore,
  hasMore,
  error: videosError,
  loadMore,
  retry,
  reset,
} = useInfiniteSearch<Video>((search, offset, limit) => {
  const query = new URLSearchParams({ search, offset: String(offset), limit: String(limit) })
  if (languageId.value) query.set('language_id', String(languageId.value))
  return api.get<Page<Video>>(`${apiPath.value}/videos?${query}`)
})

async function loadLanguages() {
  const path = apiPath.value
  try {
    const list = await api.get<VideoLanguage[]>(`${path}/video-languages`)
    if (path === apiPath.value) languages.value = list
  } catch {
    // The filter is optional: without it, all videos are listed.
    if (path === apiPath.value) languages.value = []
  }
}
watch(languageId, () => reset())
watch(apiPath, () => {
  languages.value = []
  // Clearing a filter reloads the list through its own watcher.
  const filtered = languageId.value !== 0 || search.value !== ''
  languageId.value = 0
  search.value = ''
  if (!filtered) reset()
  run()
  loadLanguages()
})
onMounted(() => {
  run()
  loadLanguages()
})

const selectedId = computed(() => {
  const v = Number(route.query.v)
  return Number.isSafeInteger(v) && v > 0 ? v : null
})
const selected = computed<Video | null>(
  () => videos.value.find((x) => x.id === selectedId.value) ?? directVideo.value,
)
// A direct link to a video that isn't in the loaded page: fetch just that one.
watch(
  () => [apiPath.value, selectedId.value] as const,
  async ([path, id]) => {
    directVideo.value = null
    directVideoError.value = null
    if (id === null || videos.value.some((v) => v.id === id)) return
    const query = new URLSearchParams({ id: String(id), offset: '0', limit: '1' })
    try {
      const page = await api.get<Page<Video>>(`${path}/videos?${query}`)
      if (selectedId.value !== id) return
      directVideo.value = page.items[0] ?? null
      if (!directVideo.value) directVideoError.value = 'This video is not available.'
    } catch (err) {
      if (selectedId.value === id) directVideoError.value = errorMessage(err)
    }
  },
  { immediate: true },
)

const selectedYoutubeId = computed(() => selected.value?.youtube_id ?? null)
const selectedEmbedUrl = computed(() => selected.value?.embed_url ?? null)

/** Where to start the selected video (its saved position), once read from IndexedDB. */
const resume = ref<{ youtubeId: string; seconds: number } | null>(null)
watch(
  selectedYoutubeId,
  async (youtubeId) => {
    resume.value = null
    if (!youtubeId) return
    const seconds = await getVideoPosition(youtubeId)
    if (selectedYoutubeId.value === youtubeId) resume.value = { youtubeId, seconds }
  },
  { immediate: true },
)

/** Only YouTube embed URLs go into the iframe. */
const embedOk = computed(() => {
  const url = selectedEmbedUrl.value
  if (!url) return false
  try {
    const u = new URL(url)
    return (
      u.protocol === 'https:' &&
      ['www.youtube-nocookie.com', 'www.youtube.com'].includes(u.hostname) &&
      u.pathname.startsWith('/embed/')
    )
  } catch {
    return false
  }
})
/**
 * The iframe URL, built from strings alone (not the video object), so a reload of the list
 * mid-video doesn't rebuild it and restart the player. Null until the start is known.
 */
const safeEmbed = computed(() => {
  if (!embedOk.value || resume.value?.youtubeId !== selectedYoutubeId.value) return null
  // enablejsapi lets the page read the position, to resume there next time.
  const params = new URLSearchParams({
    rel: '0',
    modestbranding: '1',
    enablejsapi: '1',
    origin: window.location.origin,
  })
  if (resume.value.seconds) params.set('start', String(resume.value.seconds))
  return `${selectedEmbedUrl.value}?${params}`
})

/** Remember where the viewer stopped (this browser only). */
const playerFrame = ref<HTMLIFrameElement | null>(null)
useVideoResume(
  playerFrame,
  computed(() => (safeEmbed.value ? selectedYoutubeId.value : null)),
)

/** Other videos of the subject, shown under the player. */
const upNext = computed(() => videos.value.filter((v) => v.id !== selected.value?.id))

/** YouTube ids marked finished (this browser only), read for each video as it loads. */
const finished = ref(new Set<string>())
const checkedFinished = new Set<string>()
watch(
  () =>
    [...videos.value, ...(directVideo.value ? [directVideo.value] : [])].map((v) => v.youtube_id),
  async (ids) => {
    const unchecked = [...new Set(ids)].filter((id) => !checkedFinished.has(id))
    if (!unchecked.length) return
    unchecked.forEach((id) => checkedFinished.add(id))
    const marked = await getFinishedVideos(unchecked)
    if (marked.size) finished.value = new Set([...finished.value, ...marked])
  },
  { immediate: true },
)
const finishError = ref(false)
async function toggleFinished(v: Video) {
  const mark = !finished.value.has(v.youtube_id)
  if (!(await setVideoFinished(v.youtube_id, mark))) {
    finishError.value = true
    return
  }
  const next = new Set(finished.value)
  if (mark) next.add(v.youtube_id)
  else next.delete(v.youtube_id)
  finished.value = next
}

function open(v: Video) {
  router.push({ query: { v: String(v.id) } })
}
</script>

<template>
  <div class="mx-auto max-w-6xl px-4 py-6">
    <div class="mb-4 flex flex-wrap items-center gap-2">
      <v-btn
        v-if="selectedId !== null"
        variant="text"
        prepend-icon="mdi-arrow-left"
        :to="{ query: {} }"
        class="-ml-3"
        >All videos</v-btn
      >
      <v-btn
        v-else
        variant="text"
        prepend-icon="mdi-arrow-left"
        :to="subject ? `/categories/${subject.category_slug}` : '/'"
        class="-ml-3"
        >{{ subject ? `${subject.category_name} subjects` : 'Home' }}</v-btn
      >
      <h1 class="text-xl font-bold text-ctp-text sm:text-2xl">
        {{ subject?.name ?? 'Videos' }}
        <span class="font-normal text-ctp-subtext0">· Videos</span>
      </h1>
    </div>

    <SkeletonBlock v-if="loading && !subject" class="aspect-video w-full" />
    <EmptyState
      v-else-if="error && !subject"
      title="Couldn't load videos"
      :message="error"
      icon="mdi-alert-outline"
    >
      <v-btn variant="tonal" color="primary" prepend-icon="mdi-refresh" @click="run"
        >Try again</v-btn
      >
    </EmptyState>

    <!-- Player -->
    <template v-else-if="selectedId !== null">
      <EmptyState
        v-if="directVideoError"
        title="Couldn't load this video"
        :message="directVideoError"
        icon="mdi-alert-outline"
      />
      <SkeletonBlock v-else-if="!selected" class="aspect-video w-full" />
      <template v-else>
        <div
          class="animate__animated animate__fadeIn -mx-4 aspect-video overflow-hidden bg-black sm:mx-0 sm:w-full sm:rounded-xl sm:border sm:border-ctp-surface0"
        >
          <SkeletonBlock v-if="embedOk && !safeEmbed" class="h-full w-full" />
          <iframe
            v-else-if="safeEmbed"
            ref="playerFrame"
            :key="safeEmbed"
            :src="safeEmbed"
            :title="selected.title"
            class="h-full w-full"
            allow="
              accelerometer;
              autoplay;
              clipboard-write;
              encrypted-media;
              gyroscope;
              picture-in-picture;
              web-share;
            "
            referrerpolicy="strict-origin-when-cross-origin"
            allowfullscreen
          />
          <EmptyState
            v-else
            title="This video cannot be displayed"
            message="Its link is not a YouTube embed."
            icon="mdi-alert-outline"
          />
        </div>
        <div class="mt-4 space-y-1">
          <div class="flex items-start justify-between gap-3">
            <h2 class="min-w-0 flex-1 text-base font-semibold break-words text-ctp-text sm:text-lg">
              {{ selected.title }}
            </h2>
            <v-btn
              class="shrink-0"
              size="small"
              :variant="finished.has(selected.youtube_id) ? 'flat' : 'tonal'"
              :color="finished.has(selected.youtube_id) ? 'success' : undefined"
              :prepend-icon="
                finished.has(selected.youtube_id) ? 'mdi-check-circle' : 'mdi-close-circle-outline'
              "
              :aria-pressed="finished.has(selected.youtube_id)"
              @click="toggleFinished(selected)"
              >Finished</v-btn
            >
          </div>
          <p class="flex flex-wrap items-center gap-x-3 gap-y-1 text-xs text-ctp-overlay1">
            <span class="flex items-center gap-1">
              <v-icon icon="mdi-translate" size="14" /> {{ selected.language_name }}
            </span>
            <span v-if="selected.created_by_name">Created by {{ selected.created_by_name }}</span>
          </p>
          <p v-if="selected.description" class="whitespace-pre-line pt-2 text-sm text-ctp-subtext0">
            {{ selected.description }}
          </p>
        </div>
        <template v-if="upNext.length">
          <h3 class="mt-8 mb-3 text-sm font-semibold uppercase tracking-wide text-ctp-subtext0">
            More videos
          </h3>
          <!-- Phones: compact rows (thumbnail beside the title); wider screens: a card grid. -->
          <ul class="grid grid-cols-1 gap-3 sm:grid-cols-2 sm:gap-4 lg:grid-cols-3">
            <li v-for="v in upNext" :key="v.id" class="min-w-0">
              <v-card
                hover
                class="card-lift group relative flex h-full w-full gap-3 overflow-hidden p-2 sm:flex-col sm:gap-0 sm:p-0"
              >
                <div
                  class="relative aspect-video w-36 shrink-0 self-start overflow-hidden rounded-lg bg-ctp-surface0 sm:w-full sm:rounded-none"
                >
                  <img
                    :src="v.thumbnail_url"
                    alt=""
                    loading="lazy"
                    class="h-full w-full object-cover transition-transform duration-500 group-hover:scale-105"
                  />
                </div>
                <div class="flex min-w-0 flex-1 flex-col gap-2 sm:p-3">
                  <!-- The ::after layer stretches this button over the whole card. -->
                  <button
                    type="button"
                    class="text-left text-sm font-medium text-ctp-text after:absolute after:inset-0 group-hover:text-ctp-accent"
                    @click="open(v)"
                  >
                    <span class="line-clamp-2 break-words">{{ v.title }}</span>
                  </button>
                  <v-btn
                    class="relative z-10 mt-auto self-start sm:self-stretch"
                    size="small"
                    :variant="finished.has(v.youtube_id) ? 'flat' : 'tonal'"
                    :color="finished.has(v.youtube_id) ? 'success' : undefined"
                    :prepend-icon="
                      finished.has(v.youtube_id) ? 'mdi-check-circle' : 'mdi-close-circle-outline'
                    "
                    :aria-pressed="finished.has(v.youtube_id)"
                    @click="toggleFinished(v)"
                    >Finished</v-btn
                  >
                </div>
              </v-card>
            </li>
          </ul>
        </template>
      </template>
    </template>

    <!-- List -->
    <template v-else>
      <div class="mb-5 flex flex-col gap-3 sm:flex-row sm:items-center">
        <SearchBar
          v-model="search"
          class="flex-1"
          label="Search videos"
          placeholder="Search videos…"
        />
        <v-autocomplete
          v-if="languages.length"
          :model-value="languageId"
          :items="languageItems"
          label="Language"
          prepend-inner-icon="mdi-translate"
          hide-details
          auto-select-first
          class="w-full sm:max-w-60"
          @update:model-value="pickLanguage"
        />
      </div>
      <div
        v-if="videosLoading && videos.length === 0"
        class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3"
      >
        <SkeletonBlock v-for="i in 3" :key="i" class="aspect-video" />
      </div>
      <EmptyState
        v-else-if="videosError && videos.length === 0"
        title="Couldn't load videos"
        :message="videosError"
        icon="mdi-alert-outline"
      >
        <v-btn variant="tonal" color="primary" prepend-icon="mdi-refresh" @click="retry"
          >Try again</v-btn
        >
      </EmptyState>
      <EmptyState
        v-else-if="videos.length === 0"
        :title="search || languageId !== 0 ? 'No matching videos' : 'Coming soon'"
        :message="
          search || languageId !== 0
            ? 'Try another search or language.'
            : 'There are no videos for this subject yet.'
        "
        icon="mdi-play-circle-outline"
      />
      <template v-else>
        <ul class="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-3">
          <li
            class="min-w-0"
            v-for="(v, i) in videos"
            :key="v.id"
            data-aos="fade-up"
            :data-aos-delay="(i % 3) * 70"
          >
            <v-card hover class="card-lift flex h-full w-full flex-col overflow-hidden">
              <button
                type="button"
                class="group flex w-full flex-1 flex-col text-left"
                @click="open(v)"
              >
                <div class="relative aspect-video w-full overflow-hidden bg-ctp-surface0">
                  <img
                    :src="v.thumbnail_url"
                    alt=""
                    loading="lazy"
                    class="h-full w-full object-cover transition-transform duration-500 group-hover:scale-105"
                  />
                  <span
                    class="absolute inset-0 flex items-center justify-center bg-black/0 transition-colors group-hover:bg-black/25"
                  >
                    <v-icon
                      icon="mdi-play-circle"
                      size="52"
                      class="text-white opacity-80 drop-shadow transition-transform group-hover:scale-110"
                    />
                  </span>
                </div>
                <div class="flex flex-1 flex-col gap-1 px-4 pt-3 pb-2 sm:pt-4">
                  <h3 class="break-words font-semibold text-ctp-text group-hover:text-ctp-accent">
                    {{ v.title }}
                  </h3>
                  <p v-if="v.description" class="line-clamp-2 text-sm text-ctp-subtext0">
                    {{ v.description }}
                  </p>
                </div>
              </button>
              <div class="flex items-end justify-between gap-3 px-4 pb-3 sm:pb-4">
                <p
                  class="flex min-w-0 flex-wrap items-center gap-x-3 gap-y-1 text-xs text-ctp-overlay1"
                >
                  <span class="flex items-center gap-1">
                    <v-icon icon="mdi-translate" size="14" /> {{ v.language_name }}
                  </span>
                  <span v-if="v.created_by_name" class="flex min-w-0 items-center gap-1">
                    <v-icon icon="mdi-account-outline" size="14" />
                    <span class="truncate">Created by {{ v.created_by_name }}</span>
                  </span>
                </p>
                <v-btn
                  class="shrink-0"
                  size="small"
                  :variant="finished.has(v.youtube_id) ? 'flat' : 'tonal'"
                  :color="finished.has(v.youtube_id) ? 'success' : undefined"
                  :prepend-icon="
                    finished.has(v.youtube_id) ? 'mdi-check-circle' : 'mdi-close-circle-outline'
                  "
                  :aria-pressed="finished.has(v.youtube_id)"
                  @click="toggleFinished(v)"
                  >Finished</v-btn
                >
              </div>
            </v-card>
          </li>
        </ul>
        <InfiniteScrollSentinel
          :has-more="hasMore"
          :loading="loadingMore"
          :error="videosError"
          @load-more="videosError ? retry() : loadMore()"
        />
      </template>
    </template>
    <v-snackbar v-model="finishError" color="error" timeout="4000">
      Couldn't save: this browser's storage is unavailable.
    </v-snackbar>
  </div>
</template>
