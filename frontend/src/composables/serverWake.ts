import { computed, ref } from 'vue'

// In production the backend can be asleep and only wakes on the first request, which can take
// a while. Any request still pending after SLOW_MS counts as "slow"; the app shows a wake-up
// notice for it (ServerWakeBanner.vue).
const SLOW_MS = 2500
const slowRequests = ref(0)

/** True while at least one request has been pending longer than SLOW_MS. */
export const backendSlow = computed(() => slowRequests.value > 0)

/** Call when a request starts; call the returned function once it ends (success or failure). */
export function trackRequest(): () => void {
  let slow = false
  let ended = false
  const timer = setTimeout(() => {
    slow = true
    slowRequests.value++
  }, SLOW_MS)
  return () => {
    if (ended) return
    ended = true
    clearTimeout(timer)
    if (slow) slowRequests.value--
  }
}
