<script setup lang="ts">
/**
 * Videos (YouTube). Add one by uploading a file (the backend streams it to the site's
 * YouTube channel in pieces, see api/videoUpload.ts) or by pasting an existing YouTube link.
 */
import { computed, onBeforeUnmount, onMounted, ref } from 'vue'

import { api, errorMessage } from '@/api/client'
import {
  addableSubjects,
  loadManagedCategories,
  subjectsForEdit,
  type ManagedCategory,
} from '@/api/categories'
import type { Subject, Video, VideoConfig, VideoLanguage } from '@/api/types'
import { uploadVideo } from '@/api/videoUpload'
import CategorySubjectFilter from '@/components/admin/CategorySubjectFilter.vue'
import OwnershipBadge from '@/components/admin/OwnershipBadge.vue'
import SubjectPicker from '@/components/admin/SubjectPicker.vue'
import BaseModal from '@/components/BaseModal.vue'
import EmptyState from '@/components/EmptyState.vue'
import InfiniteScrollSentinel from '@/components/InfiniteScrollSentinel.vue'
import SearchBar from '@/components/SearchBar.vue'
import SkeletonBlock from '@/components/SkeletonBlock.vue'
import { useManagedList } from '@/composables/useManagedList'
import { useToastStore } from '@/stores/toast'

const toast = useToastStore()
const categories = ref<ManagedCategory[]>([])
const config = ref<VideoConfig | null>(null)
const languages = ref<VideoLanguage[]>([])
/** Videos added without a language are English. */
const DEFAULT_LANGUAGE_ID = 1
const subjects = computed<Subject[]>(() => categories.value.flatMap((y) => y.subjects))
const formSubjects = computed<Subject[]>(() =>
  editing.value && editing.value !== 'new'
    ? subjectsForEdit(categories.value, editing.value.subject_id)
    : addableSubjects(categories.value),
)
const {
  search,
  category: categoryFilter,
  subject: subjectFilter,
  items: videos,
  loading,
  loadingMore,
  hasMore,
  error,
  loadMore,
  retry,
  reset,
  isFiltered,
  extra,
  replaceItem,
  removeItem,
} = useManagedList<Video>('/admin/videos')

onMounted(async () => {
  try {
    const [cats, cfg, langs] = await Promise.all([
      loadManagedCategories(),
      api.get<VideoConfig>('/admin/videos/config'),
      api.get<VideoLanguage[]>('/admin/video-languages'),
    ])
    categories.value = cats
    config.value = cfg
    languages.value = langs
  } catch (err) {
    toast.error(errorMessage(err))
  }
})

const subjectName = (id: number) => subjects.value.find((s) => s.id === id)?.name ?? '?'

/** Language filter for the list ('' = all). */
const languageFilter = computed({
  get: () => extra.value.language_id ?? '',
  set: (v: string | null) => (extra.value = { ...extra.value, language_id: v ?? '' }),
})
const languageFilterItems = computed(() => [
  { title: 'All languages', value: '' },
  ...languages.value.map((l) => ({ title: l.name, value: String(l.id) })),
])

// ----- add a language -----
const addingLanguage = ref(false)
const newLanguage = ref('')
const savingLanguage = ref(false)
function openAddLanguage() {
  newLanguage.value = ''
  addingLanguage.value = true
}
async function saveLanguage() {
  const name = newLanguage.value.trim()
  if (!name || savingLanguage.value) return
  savingLanguage.value = true
  try {
    const created = await api.post<VideoLanguage>('/admin/video-languages', { name })
    languages.value = [...languages.value, created]
    // Adding one from the video form picks it for that video.
    if (editing.value) videoForm.value.language_id = created.id
    toast.success(`${created.name} added`)
    addingLanguage.value = false
  } catch (err) {
    toast.error(errorMessage(err))
  } finally {
    savingLanguage.value = false
  }
}

function formatBytes(n: number) {
  if (n < 1024 * 1024) return `${Math.max(1, Math.round(n / 1024))} KB`
  if (n < 1024 ** 3) return `${(n / 1024 / 1024).toFixed(1)} MB`
  return `${(n / 1024 ** 3).toFixed(2)} GB`
}

// ----- add / edit -----
const editing = ref<Video | 'new' | null>(null)
const source = ref<'upload' | 'link'>('upload')
const videoForm = ref({
  subject_id: 0,
  title: '',
  description: '',
  youtube_url: '',
  language_id: DEFAULT_LANGUAGE_ID,
  sort_order: 0,
  is_published: false,
})
const file = ref<File | null>(null)
const saving = ref(false)
/** 0..1 while a file is uploading. */
const uploadProgress = ref<number | null>(null)
let abort: AbortController | null = null

function openNew() {
  Object.assign(videoForm.value, {
    subject_id: addableSubjects(categories.value)[0]?.id ?? 0,
    title: '',
    description: '',
    youtube_url: '',
    language_id: DEFAULT_LANGUAGE_ID,
    sort_order: 0,
    is_published: false,
  })
  file.value = null
  source.value = config.value?.can_upload ? 'upload' : 'link'
  editing.value = 'new'
}
function openEdit(v: Video) {
  Object.assign(videoForm.value, {
    subject_id: v.subject_id,
    title: v.title,
    description: v.description ?? '',
    youtube_url: '',
    language_id: v.language_id,
    sort_order: v.sort_order,
    is_published: v.is_published,
  })
  editing.value = v
}
function onFile(picked: File | File[] | null | undefined) {
  const f = (Array.isArray(picked) ? picked[0] : picked) ?? null
  if (f && f.type && !f.type.startsWith('video/')) {
    toast.warning('Choose a video file (mp4, mov, webm, …).', 'Wrong file type')
    file.value = null
    return
  }
  if (f && config.value && f.size > config.value.max_size_bytes) {
    toast.warning('YouTube accepts files up to 256 GB.', 'File too large')
    file.value = null
    return
  }
  file.value = f
  // Suggest a title from the file name.
  if (f && !videoForm.value.title.trim())
    videoForm.value.title = f.name.replace(/\.[^.]+$/, '').slice(0, 200)
}

// Leaving the page would stop the upload.
function warnBeforeLeave(e: BeforeUnloadEvent) {
  if (uploadProgress.value !== null) e.preventDefault()
}
window.addEventListener('beforeunload', warnBeforeLeave)
onBeforeUnmount(() => {
  window.removeEventListener('beforeunload', warnBeforeLeave)
  abort?.abort()
})

async function save() {
  if (saving.value) return
  const meta = {
    subject_id: videoForm.value.subject_id,
    title: videoForm.value.title.trim(),
    description: videoForm.value.description.trim() || null,
    // Cleared field: English, the default.
    language_id: videoForm.value.language_id || DEFAULT_LANGUAGE_ID,
    sort_order: Number(videoForm.value.sort_order) || 0,
    is_published: videoForm.value.is_published,
  }
  saving.value = true
  try {
    if (editing.value !== 'new' && editing.value) {
      const updated = await api.put<Video>(`/admin/videos/${editing.value.id}`, {
        ...meta,
        description: meta.description ?? '',
      })
      replaceItem(updated)
      toast.success('Video updated')
    } else if (source.value === 'link') {
      await api.post<Video>('/admin/videos', {
        ...meta,
        title: meta.title || null,
        youtube_url: videoForm.value.youtube_url.trim(),
      })
      toast.success('Video added')
      reset()
    } else {
      if (!file.value) {
        toast.error('Choose the video file to upload')
        return
      }
      abort = new AbortController()
      uploadProgress.value = 0
      await uploadVideo(file.value, meta, (f) => (uploadProgress.value = f), abort.signal)
      toast.success(
        'Video uploaded. YouTube may take a few minutes to process it before it plays.',
        'Uploaded',
      )
      reset()
    }
    editing.value = null
  } catch (err) {
    if (err instanceof DOMException && err.name === 'AbortError') toast.info('Upload cancelled')
    else toast.error(errorMessage(err))
  } finally {
    saving.value = false
    uploadProgress.value = null
    abort = null
  }
}

function closeForm() {
  if (uploadProgress.value !== null) {
    abort?.abort()
    return
  }
  editing.value = null
}

const publishingId = ref<number | null>(null)
async function togglePublish(v: Video) {
  if (publishingId.value !== null) return
  publishingId.value = v.id
  try {
    const updated = await api.put<Video>(`/admin/videos/${v.id}`, {
      is_published: !v.is_published,
    })
    toast.success(v.is_published ? 'Video unpublished' : 'Video published')
    replaceItem(updated)
  } catch (err) {
    toast.error(errorMessage(err))
  } finally {
    publishingId.value = null
  }
}

// ----- delete -----
const deleting = ref<Video | null>(null)
const deleteOnYouTube = ref(true)
const deletingVideo = ref(false)
function askDelete(v: Video) {
  deleteOnYouTube.value = true
  deleting.value = v
}
async function confirmDelete() {
  const v = deleting.value
  if (!v || deletingVideo.value) return
  deletingVideo.value = true
  try {
    const keep = v.uploaded_by_site && !deleteOnYouTube.value ? '?keep_on_youtube=true' : ''
    await api.delete(`/admin/videos/${v.id}${keep}`)
    toast.success('Video deleted')
    removeItem(v.id)
    deleting.value = null
  } catch (err) {
    toast.error(errorMessage(err))
  } finally {
    deletingVideo.value = false
  }
}
</script>

<template>
  <div class="space-y-5">
    <div class="flex flex-wrap items-center justify-between gap-3">
      <h1 class="animate__animated animate__fadeInDown text-2xl font-bold text-ctp-text">Videos</h1>
      <v-btn color="primary" prepend-icon="mdi-plus" :disabled="!subjects.length" @click="openNew"
        >Add video
      </v-btn>
    </div>
    <v-alert type="info" icon="mdi-youtube" class="text-sm">
      Videos are hosted on YouTube and embedded on the subject's Videos page.
      <template v-if="config?.can_upload">
        Uploaded files go to the site's YouTube channel as
        <strong>{{ config.privacy_status }}</strong> videos; you can also add an existing YouTube
        link.
      </template>
      <template v-else-if="config">
        Uploading files isn't set up on this server yet (see
        <code class="rounded bg-ctp-surface0 px-1">docs/AI-SPEC.md</code>), so add videos by their
        YouTube link.
      </template>
    </v-alert>

    <CategorySubjectFilter
      v-model:category="categoryFilter"
      v-model:subject="subjectFilter"
      :categories="categories"
    />
    <div class="flex flex-wrap items-center gap-3">
      <v-autocomplete
        v-model="languageFilter"
        :items="languageFilterItems"
        label="Language"
        prepend-inner-icon="mdi-translate"
        hide-details
        auto-select-first
        class="w-full sm:max-w-xs"
      />
      <v-btn variant="tonal" prepend-icon="mdi-plus" @click="openAddLanguage">Add language</v-btn>
    </div>
    <SearchBar v-model="search" label="Search videos" placeholder="Search videos…" />

    <div v-if="loading && !videos.length" class="space-y-2">
      <SkeletonBlock v-for="i in 3" :key="i" class="h-20" />
    </div>
    <EmptyState
      v-else-if="error && !videos.length"
      title="Couldn't load videos"
      :message="error"
      icon="mdi-alert-outline"
    >
      <v-btn variant="tonal" color="primary" prepend-icon="mdi-refresh" @click="retry"
        >Try again</v-btn
      >
    </EmptyState>
    <EmptyState
      v-else-if="!videos.length && isFiltered()"
      title="No matching videos"
      message="No video matches the search and the selected category, subject and language."
      icon="mdi-filter-remove-outline"
    />
    <EmptyState v-else-if="!videos.length" title="No videos yet" icon="mdi-play-circle-outline" />
    <template v-else>
      <ul class="space-y-2">
        <v-card
          v-for="(v, i) in videos"
          :key="v.id"
          tag="li"
          class="card-lift flex flex-wrap items-center gap-3 p-3"
          data-aos="fade-up"
          :data-aos-delay="(i % 20 < 6 ? i % 20 : 6) * 40"
        >
          <img
            :src="v.thumbnail_url"
            alt=""
            loading="lazy"
            class="aspect-video w-28 shrink-0 rounded-lg bg-ctp-surface0 object-cover"
          />
          <div class="min-w-0 flex-1">
            <p class="font-medium text-ctp-text">{{ v.title }}</p>
            <p class="text-xs text-ctp-subtext0">
              {{ subjectName(v.subject_id) }} · {{ v.language_name }} · order {{ v.sort_order }} ·
              {{ v.uploaded_by_site ? 'uploaded' : 'linked' }}
            </p>
          </div>
          <v-chip
            size="small"
            :color="v.is_published ? 'success' : undefined"
            variant="tonal"
            :prepend-icon="v.is_published ? 'mdi-earth' : 'mdi-eye-off-outline'"
          >
            {{ v.is_published ? 'Published' : 'Hidden' }}
          </v-chip>
          <v-btn
            variant="tonal"
            size="small"
            :color="v.is_published ? undefined : 'success'"
            :prepend-icon="v.is_published ? 'mdi-eye-off-outline' : 'mdi-publish'"
            :loading="publishingId === v.id"
            :disabled="publishingId !== null && publishingId !== v.id"
            @click="togglePublish(v)"
          >
            {{ v.is_published ? 'Unpublish' : 'Publish' }}
          </v-btn>
          <v-btn
            variant="text"
            size="small"
            icon="mdi-youtube"
            :href="v.watch_url"
            target="_blank"
            rel="noopener noreferrer"
            aria-label="Open on YouTube"
          />
          <v-btn
            variant="text"
            size="small"
            icon="mdi-pencil-outline"
            aria-label="Edit"
            @click="openEdit(v)"
          />
          <OwnershipBadge :item="v" />
          <v-btn
            v-if="v.access !== 'shared'"
            variant="text"
            size="small"
            icon="mdi-delete-outline"
            color="error"
            aria-label="Delete"
            @click="askDelete(v)"
          />
        </v-card>
      </ul>
      <InfiniteScrollSentinel
        :has-more="hasMore"
        :loading="loadingMore"
        :error="error"
        @load-more="error ? retry() : loadMore()"
      />
    </template>

    <BaseModal
      :open="!!editing"
      :title="editing === 'new' ? 'Add video' : 'Edit video'"
      :persistent="uploadProgress !== null"
      @close="closeForm"
    >
      <v-form
        id="video-form"
        class="space-y-4"
        :disabled="uploadProgress !== null"
        @submit.prevent="save"
      >
        <v-btn-toggle
          v-if="editing === 'new'"
          v-model="source"
          mandatory
          color="primary"
          variant="outlined"
          divided
          density="comfortable"
          class="w-full"
        >
          <v-btn
            value="upload"
            class="flex-1"
            prepend-icon="mdi-upload"
            :disabled="!config?.can_upload"
            >Upload file</v-btn
          >
          <v-btn value="link" class="flex-1" prepend-icon="mdi-link-variant">YouTube link</v-btn>
        </v-btn-toggle>

        <SubjectPicker v-model="videoForm.subject_id" :subjects="formSubjects" />
        <v-file-input
          v-if="editing === 'new' && source === 'upload'"
          :model-value="file"
          label="Video file"
          accept="video/*"
          prepend-inner-icon="mdi-filmstrip"
          show-size
          @update:model-value="onFile"
        />
        <v-text-field
          v-if="editing === 'new' && source === 'link'"
          v-model="videoForm.youtube_url"
          label="YouTube link"
          placeholder="https://www.youtube.com/watch?v=…"
          prepend-inner-icon="mdi-youtube"
          hint="Public or unlisted video that allows embedding"
          persistent-hint
          required
        />
        <div class="flex items-start gap-2">
          <v-autocomplete
            v-model="videoForm.language_id"
            :items="languages"
            item-title="name"
            item-value="id"
            label="Language"
            prepend-inner-icon="mdi-translate"
            auto-select-first
            class="flex-1"
          />
          <v-btn
            variant="text"
            icon="mdi-plus"
            class="mt-2"
            aria-label="Add a language"
            @click="openAddLanguage"
          />
        </div>
        <v-text-field
          v-model="videoForm.title"
          :label="editing === 'new' && source === 'link' ? 'Title (optional)' : 'Title'"
          :placeholder="editing === 'new' && source === 'link' ? 'from YouTube' : undefined"
          :required="!(editing === 'new' && source === 'link')"
          maxlength="200"
        />
        <v-textarea
          v-model="videoForm.description"
          label="Description (optional)"
          rows="3"
          auto-grow
          maxlength="5000"
        />
        <p
          v-if="editing && editing !== 'new'"
          class="-mt-2 flex items-start gap-1 text-xs text-ctp-subtext0"
        >
          <v-icon icon="mdi-youtube" size="14" class="mt-0.5" />
          {{
            editing.uploaded_by_site
              ? 'A new title or description is also saved on YouTube.'
              : 'Added by link: the title and description change on this site only, not on YouTube.'
          }}
        </p>
        <div class="grid grid-cols-2 items-center gap-3">
          <v-text-field v-model.number="videoForm.sort_order" label="Order" type="number" />
          <v-switch v-model="videoForm.is_published" label="Published" color="success" />
        </div>
        <div v-if="uploadProgress !== null" class="space-y-1">
          <v-progress-linear
            :model-value="uploadProgress * 100"
            color="primary"
            height="8"
            rounded
            striped
          />
          <p class="text-xs text-ctp-subtext0">
            Uploading to YouTube… {{ Math.floor(uploadProgress * 100) }}%
            <template v-if="file">
              ({{ formatBytes(uploadProgress * file.size) }} of
              {{ formatBytes(file.size) }})</template
            >. Keep this page open.
          </p>
        </div>
      </v-form>
      <template #footer>
        <v-btn variant="text" @click="closeForm">{{
          uploadProgress !== null ? 'Cancel upload' : 'Cancel'
        }}</v-btn>
        <v-btn
          color="primary"
          type="submit"
          form="video-form"
          :prepend-icon="
            editing === 'new' && source === 'upload' ? 'mdi-upload' : 'mdi-content-save-outline'
          "
          :loading="saving"
          >{{ editing === 'new' && source === 'upload' ? 'Upload' : 'Save' }}</v-btn
        >
      </template>
    </BaseModal>

    <BaseModal
      :open="addingLanguage"
      title="Add language"
      size="sm"
      @close="addingLanguage = false"
    >
      <v-form id="language-form" @submit.prevent="saveLanguage">
        <v-text-field
          v-model="newLanguage"
          label="Language name"
          placeholder="e.g. French"
          maxlength="50"
          autofocus
          required
          hint="Videos can then be marked as this language and filtered by it."
          persistent-hint
        />
      </v-form>
      <template #footer>
        <v-btn variant="text" @click="addingLanguage = false">Cancel</v-btn>
        <v-btn
          color="primary"
          type="submit"
          form="language-form"
          prepend-icon="mdi-plus"
          :loading="savingLanguage"
          :disabled="!newLanguage.trim()"
          >Add</v-btn
        >
      </template>
    </BaseModal>

    <BaseModal :open="!!deleting" title="Delete video?" size="sm" @close="deleting = null">
      <v-alert type="error" icon="mdi-delete-alert-outline">
        "{{ deleting?.title }}" will be removed from this site.
      </v-alert>
      <v-checkbox
        v-if="deleting?.uploaded_by_site"
        v-model="deleteOnYouTube"
        label="Also delete it from the YouTube channel"
        color="error"
        hide-details
        class="mt-2"
      />
      <p v-else class="mt-3 text-sm text-ctp-subtext0">
        It was added by link, so the video stays on YouTube.
      </p>
      <template #footer>
        <v-btn variant="text" @click="deleting = null">Cancel</v-btn>
        <v-btn
          color="error"
          prepend-icon="mdi-delete-outline"
          :loading="deletingVideo"
          @click="confirmDelete"
          >Delete</v-btn
        >
      </template>
    </BaseModal>
  </div>
</template>
