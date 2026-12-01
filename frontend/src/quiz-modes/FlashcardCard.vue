<script setup lang="ts">
/** Presentational flashcard (used by the player and by the admin preview). */
import { computed } from 'vue'

import type { Question } from '@/api/types'
import QuizText from '@/components/QuizText.vue'
import ZoomableImage from '@/components/ZoomableImage.vue'

import { correctOptions } from './utils'

const props = defineProps<{ question: Question; flipped: boolean }>()
const emit = defineEmits<{ flip: [] }>()

// Without an explicit answer, the back shows the correct option(s).
const fallbackOptions = computed(() =>
  !props.question.answer_text && !props.question.answer_image_url
    ? correctOptions(props.question)
    : [],
)
</script>

<template>
  <div class="animate__animated animate__zoomIn animate__faster [perspective:1600px]">
    <div
      role="button"
      tabindex="0"
      :aria-label="
        flipped ? 'Card back. Press to show the front.' : 'Card front. Press to reveal the answer.'
      "
      :aria-pressed="flipped"
      class="relative h-[min(26rem,60svh)] min-h-[16rem] w-full cursor-pointer rounded-xl transition-transform duration-500 [transform-style:preserve-3d] focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-ctp-accent sm:h-[26rem]"
      :class="flipped ? '[transform:rotateY(180deg)]' : ''"
      @click="emit('flip')"
      @keydown.enter.prevent="emit('flip')"
    >
      <!-- Front -->
      <v-card
        tag="section"
        class="absolute inset-0 flex flex-col [backface-visibility:hidden]"
        :aria-hidden="flipped"
      >
        <header
          class="flex items-center gap-1.5 px-4 pt-3 text-xs font-semibold tracking-wide text-ctp-overlay1 uppercase sm:px-5"
        >
          <v-icon icon="mdi-help-circle-outline" size="14" />Question
        </header>
        <div
          class="flex min-h-0 flex-1 flex-col items-center justify-center-safe gap-4 overflow-y-auto px-4 py-3 sm:px-6"
        >
          <QuizText
            v-if="question.prompt"
            :source="question.prompt"
            :format="question.text_format"
            class="w-full text-center text-lg leading-relaxed font-medium break-words text-ctp-text sm:text-xl"
          />
          <div v-if="question.image_url" class="w-full">
            <ZoomableImage
              :src="question.image_url"
              :alt="question.image_alt"
              img-class="mx-auto max-h-[18rem] w-full object-contain"
            />
          </div>
        </div>
        <footer class="flex items-center justify-center gap-1.5 pb-3 text-xs text-ctp-overlay1">
          <v-icon icon="mdi-rotate-3d-variant" size="14" />
          <span class="sm:hidden">Tap to reveal the answer</span>
          <span class="hidden sm:inline">Click or press Space to flip</span>
        </footer>
      </v-card>

      <!-- Back -->
      <v-card
        tag="section"
        class="absolute inset-0 flex flex-col border-ctp-accent/50 [backface-visibility:hidden] [transform:rotateY(180deg)]"
        :aria-hidden="!flipped"
      >
        <header
          class="flex items-center gap-1.5 px-4 pt-3 text-xs font-semibold tracking-wide text-ctp-accent uppercase sm:px-5"
        >
          <v-icon icon="mdi-lightbulb-on-outline" size="14" />Answer
        </header>
        <div
          class="flex min-h-0 flex-1 flex-col items-center justify-center-safe gap-4 overflow-y-auto px-4 py-3 sm:px-6"
        >
          <QuizText
            v-if="question.answer_text"
            :source="question.answer_text"
            :format="question.text_format"
            class="w-full text-center text-lg leading-relaxed font-medium break-words text-ctp-text sm:text-xl"
          />
          <div v-if="question.answer_image_url" class="w-full">
            <ZoomableImage
              :src="question.answer_image_url"
              :alt="question.answer_image_alt"
              img-class="mx-auto max-h-[16rem] w-full object-contain"
            />
          </div>
          <ul v-if="fallbackOptions.length" class="flex w-full flex-col items-center gap-3">
            <li
              v-for="o in fallbackOptions"
              :key="o.id"
              class="flex w-full flex-col items-center gap-2"
            >
              <QuizText
                v-if="o.text"
                :source="o.text"
                :format="question.text_format"
                class="w-full text-center text-lg font-medium break-words text-ctp-text sm:text-xl"
              />
              <ZoomableImage
                v-if="o.image_url"
                :src="o.image_url"
                :alt="o.image_alt"
                img-class="mx-auto max-h-48 w-full object-contain"
              />
            </li>
          </ul>
          <div
            v-if="question.explanation || question.explanation_image_url"
            class="w-full border-t border-ctp-surface0 pt-3"
          >
            <QuizText
              v-if="question.explanation"
              :source="question.explanation"
              :format="question.text_format"
              class="text-center text-sm text-ctp-subtext1"
            />
            <ZoomableImage
              v-if="question.explanation_image_url"
              :src="question.explanation_image_url"
              alt="Explanation diagram"
              img-class="mx-auto mt-2 max-h-40 w-full object-contain"
            />
          </div>
        </div>
      </v-card>
    </div>
  </div>
</template>
