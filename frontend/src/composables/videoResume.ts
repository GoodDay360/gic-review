/**
 * Remembers where a viewer stopped in each YouTube video (this browser only, IndexedDB:
 * `utils/videoPositions`), so the player picks up there next time. The position is read through YouTube's IFrame Player
 * API, which drives the existing embed iframe (it needs `enablejsapi=1` in its URL).
 */
import { onBeforeUnmount, watch, type Ref } from 'vue'

import { clearVideoPosition, saveVideoPosition } from '@/utils/videoPositions'

/** Positions closer than this to the start aren't worth resuming. */
const MIN_RESUME_SECONDS = 5
/** Within this many seconds of the end, the video counts as finished. */
const END_MARGIN_SECONDS = 15
const SAVE_EVERY_MS = 5000

/** The parts of the YouTube IFrame API used here. */
interface YTPlayer {
  getCurrentTime(): number
  getDuration(): number
  destroy(): void
}
interface YTNamespace {
  Player: new (
    el: HTMLIFrameElement,
    opts: { events: { onStateChange?: (e: { data: number }) => void } },
  ) => YTPlayer
  PlayerState: { ENDED: number; PLAYING: number; PAUSED: number }
}
declare global {
  interface Window {
    YT?: YTNamespace
    onYouTubeIframeAPIReady?: () => void
  }
}

let apiPromise: Promise<YTNamespace> | null = null
function loadApi(): Promise<YTNamespace> {
  if (window.YT?.Player) return Promise.resolve(window.YT)
  apiPromise ??= new Promise((resolve, reject) => {
    const previous = window.onYouTubeIframeAPIReady
    window.onYouTubeIframeAPIReady = () => {
      previous?.()
      resolve(window.YT!)
    }
    const script = document.createElement('script')
    script.src = 'https://www.youtube.com/iframe_api'
    script.async = true
    script.onerror = () => {
      apiPromise = null
      script.remove()
      reject(new Error('YouTube IFrame API failed to load'))
    }
    document.head.appendChild(script)
  })
  return apiPromise
}

/**
 * Tracks the playback position of the video in `iframe` and saves it under `youtubeId`.
 * Re-attaches whenever the iframe or video changes.
 */
export function useVideoResume(
  iframe: Ref<HTMLIFrameElement | null | undefined>,
  youtubeId: Ref<string | null | undefined>,
) {
  let player: YTPlayer | null = null
  let id: string | null = null
  let timer: ReturnType<typeof setInterval> | undefined

  function save() {
    if (!player || !id) return
    try {
      const t = player.getCurrentTime()
      const d = player.getDuration()
      if (!Number.isFinite(t) || t <= 0) return
      if (d > 0 && t >= d - END_MARGIN_SECONDS) void clearVideoPosition(id)
      else if (t >= MIN_RESUME_SECONDS) void saveVideoPosition(id, t)
    } catch {
      /* player not ready yet */
    }
  }

  function stopTimer() {
    clearInterval(timer)
    timer = undefined
  }

  function detach() {
    save()
    stopTimer()
    // destroy() would remove the iframe Vue owns; just drop the reference.
    player = null
    id = null
  }

  watch(
    [iframe, youtubeId] as const,
    async ([el, vid]) => {
      detach()
      if (!el || !vid) return
      let YT: YTNamespace
      try {
        YT = await loadApi()
      } catch {
        return // no resume, the video still plays
      }
      if (iframe.value !== el || youtubeId.value !== vid) return
      id = vid
      player = new YT.Player(el, {
        events: {
          onStateChange: ({ data }) => {
            if (data === YT.PlayerState.PLAYING) {
              timer ??= setInterval(save, SAVE_EVERY_MS)
            } else {
              stopTimer()
              if (data === YT.PlayerState.ENDED) void clearVideoPosition(vid)
              else save()
            }
          },
        },
      })
    },
    { immediate: true, flush: 'post' },
  )

  window.addEventListener('pagehide', save)
  onBeforeUnmount(() => {
    window.removeEventListener('pagehide', save)
    detach()
  })
}
