<script setup lang="ts">
import { backendSlow } from '@/composables/serverWake'
</script>

<template>
  <!-- Wake-up notice: the prod backend can sleep and take a while to answer the first request. -->
  <Transition
    enter-active-class="animate__animated animate__fadeInDown animate__faster"
    leave-active-class="animate__animated animate__fadeOutUp animate__faster"
  >
    <div
      v-if="backendSlow"
      class="pointer-events-none fixed inset-x-0 top-[72px] z-[1010] flex justify-center px-4"
    >
      <div
        role="status"
        class="flex items-center gap-2 rounded-full border border-ctp-surface1 bg-ctp-mantle px-4 py-2 text-sm text-ctp-subtext1 shadow-lg"
      >
        <v-progress-circular indeterminate size="16" width="2" color="primary" />
        Waking up the server, this can take a moment…
      </div>
    </div>
  </Transition>
</template>
