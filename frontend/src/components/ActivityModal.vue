<script setup lang="ts">
import { useRouter } from 'vue-router'

import type { Subject } from '@/api/types'
import { useToastStore } from '@/stores/toast'
import { categoryPath, subjectPagePath, type SubjectPage } from '@/utils/subjectPaths'

import BaseModal from './BaseModal.vue'

const props = defineProps<{ subject: Subject | null }>()
const emit = defineEmits<{ close: [] }>()
const router = useRouter()
const toast = useToastStore()

// No `close` here: the page navigates away, and Back returns to this modal.
function go(page: SubjectPage) {
  if (!props.subject) return
  router.push(subjectPagePath(props.subject.category_slug, props.subject.slug, page))
}

/** Share this subject's link (native share sheet on phones, otherwise copy it). */
async function share() {
  const subject = props.subject
  if (!subject) return
  const url = new URL(
    router.resolve(categoryPath(subject.category_slug, subject.slug)).href,
    window.location.origin,
  ).href
  if (navigator.share) {
    try {
      await navigator.share({ title: subject.name, url })
      return
    } catch (err) {
      if (err instanceof DOMException && err.name === 'AbortError') return
      // Share sheet unavailable: fall back to copying.
    }
  }
  try {
    await navigator.clipboard.writeText(url)
    toast.success('Link copied to clipboard')
  } catch {
    toast.warning(url, 'Couldn’t copy the link')
  }
}
</script>

<template>
  <BaseModal
    :open="!!props.subject"
    :title="props.subject?.name ?? ''"
    description="What would you like to do?"
    :close-on-back="false"
    @close="emit('close')"
  >
    <template #header-prepend>
      <v-btn
        icon="mdi-share-variant-outline"
        variant="text"
        size="small"
        aria-label="Share link"
        title="Share link"
        @click="share"
      />
    </template>
    <div v-if="props.subject" class="grid gap-3 sm:grid-cols-2">
      <v-card
        tag="button"
        type="button"
        hover
        class="w-full card-lift flex flex-col items-start gap-2 p-5 text-left"
        :disabled="!props.subject.has_review"
        @click="go('review')"
      >
        <v-avatar color="primary" variant="tonal" rounded="lg">
          <v-icon icon="mdi-book-open-page-variant-outline" />
        </v-avatar>
        <span class="font-semibold text-ctp-text">Interactive Review</span>
        <span class="text-sm text-ctp-subtext0">
          {{ props.subject.has_review ? 'Read the interactive study guide.' : 'Coming soon' }}
        </span>
      </v-card>
      <v-card
        tag="button"
        type="button"
        hover
        class="w-full card-lift flex flex-col items-start gap-2 p-5 text-left"
        @click="go('quizzes')"
      >
        <v-avatar color="primary" variant="tonal" rounded="lg">
          <v-icon icon="mdi-format-list-checks" />
        </v-avatar>
        <span class="font-semibold text-ctp-text">Quiz</span>
        <span class="text-sm text-ctp-subtext0">Practice with QCM or flashcards.</span>
      </v-card>
      <v-card
        tag="button"
        type="button"
        hover
        class="w-full card-lift flex flex-col items-start gap-2 p-5 text-left sm:col-span-2"
        :disabled="!props.subject.video_count"
        @click="go('videos')"
      >
        <v-avatar color="primary" variant="tonal" rounded="lg">
          <v-icon icon="mdi-play-circle-outline" />
        </v-avatar>
        <span class="font-semibold text-ctp-text">Video</span>
        <span class="text-sm text-ctp-subtext0">
          {{ props.subject.video_count ? 'Watch the lesson videos.' : 'Coming soon' }}
        </span>
      </v-card>
    </div>
  </BaseModal>
</template>
