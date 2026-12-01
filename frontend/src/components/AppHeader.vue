<script setup lang="ts">
import { computed, ref } from 'vue'
import { useRouter } from 'vue-router'

import { APP_NAME } from '@/config'
import { useAuthStore } from '@/stores/auth'
import { useToastStore } from '@/stores/toast'

import ThemePicker from './ThemePicker.vue'

const auth = useAuthStore()
const toast = useToastStore()
const router = useRouter()
const loggingOut = ref(false)
const menuOpen = ref(false)
const isStaff = computed(() => auth.isStaff)

async function logout() {
  if (loggingOut.value) return
  loggingOut.value = true
  try {
    await auth.logout()
    toast.success('You have been signed out.', 'Signed out')
    router.push('/')
  } catch {
    toast.warning('The server could not be reached, but you were signed out on this device.')
    router.push('/')
  } finally {
    loggingOut.value = false
  }
}
</script>

<template>
  <v-app-bar flat height="60" class="border-b border-ctp-surface0 bg-ctp-mantle/90 backdrop-blur">
    <div class="mx-auto flex w-full max-w-6xl items-center justify-between gap-3 px-4">
      <RouterLink
        to="/"
        class="group flex items-center gap-2 font-bold tracking-tight text-ctp-text"
      >
        <v-avatar
          color="primary"
          rounded="lg"
          size="36"
          class="text-sm font-extrabold transition-transform group-hover:rotate-6"
        >
          GR
        </v-avatar>
        <span class="text-lg whitespace-nowrap">{{ APP_NAME }}</span>
      </RouterLink>
      <nav class="hidden items-center gap-1 sm:flex">
        <v-btn
          icon
          variant="text"
          size="small"
          href="https://github.com/GoodDay360/gic-review/blob/main/docs/README.md"
          target="_blank"
          rel="noopener noreferrer"
          aria-label="Documentation (opens in a new tab)"
        >
          <v-icon icon="mdi-file-document-outline" />
          <v-tooltip activator="parent">Documentation</v-tooltip>
        </v-btn>
        <ThemePicker />
        <template v-if="isStaff">
          <v-btn
            to="/admin"
            variant="tonal"
            color="primary"
            prepend-icon="mdi-view-dashboard-outline"
          >
            Dashboard
          </v-btn>
          <v-btn
            icon
            variant="text"
            size="small"
            aria-label="Log out"
            :loading="loggingOut"
            @click="logout"
          >
            <v-icon icon="mdi-logout" />
            <v-tooltip activator="parent">Log out</v-tooltip>
          </v-btn>
        </template>
        <v-btn v-else to="/login" variant="text" size="small" prepend-icon="mdi-login">
          Staff login
        </v-btn>
      </nav>

      <!-- Phones: everything moves into one menu so the bar never overflows. -->
      <v-menu v-model="menuOpen" location="bottom end" offset="8">
        <template #activator="{ props }">
          <v-btn
            v-bind="props"
            :icon="menuOpen ? 'mdi-close' : 'mdi-menu'"
            variant="text"
            class="sm:hidden"
            aria-label="Menu"
          />
        </template>
        <v-list min-width="240" nav density="comfortable" class="p-2">
          <v-list-item
            v-if="isStaff"
            to="/admin"
            prepend-icon="mdi-view-dashboard-outline"
            title="Dashboard"
            rounded="lg"
          />
          <v-list-item
            href="https://github.com/GoodDay360/gic-review/blob/main/docs/README.md"
            target="_blank"
            rel="noopener noreferrer"
            prepend-icon="mdi-file-document-outline"
            append-icon="mdi-open-in-new"
            title="Documentation"
            rounded="lg"
          />
          <ThemePicker list-item />
          <v-divider class="my-1" />
          <v-list-item
            v-if="isStaff"
            prepend-icon="mdi-logout"
            title="Log out"
            rounded="lg"
            :disabled="loggingOut"
            @click="logout"
          />
          <v-list-item
            v-else
            to="/login"
            prepend-icon="mdi-login"
            title="Staff login"
            rounded="lg"
          />
        </v-list>
      </v-menu>
    </div>
  </v-app-bar>
</template>
