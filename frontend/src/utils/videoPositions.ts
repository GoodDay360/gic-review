/** Where the viewer stopped in each YouTube video (this browser only, IndexedDB). */
import { MAX_SAVED_VIDEO_POSITIONS } from '@/config'
import { deleteRecord, getRecord, putCapped } from '@/utils/browserDb'

/** Saved position (whole seconds) to start the video at, or 0. */
export async function getVideoPosition(youtubeId: string): Promise<number> {
  try {
    const saved = await getRecord('video-positions', youtubeId)
    return saved && Number.isFinite(saved.seconds) && saved.seconds > 0
      ? Math.floor(saved.seconds)
      : 0
  } catch {
    return 0
  }
}

/** Saves the position, replacing this video's previous one (or the oldest at the cap). */
export async function saveVideoPosition(youtubeId: string, seconds: number): Promise<void> {
  try {
    await putCapped(
      'video-positions',
      { youtubeId, seconds: Math.floor(seconds), savedAt: Date.now() },
      MAX_SAVED_VIDEO_POSITIONS,
    )
  } catch {
    /* storage unavailable: the video just won't resume */
  }
}

/** Forgets the position (the video was finished). */
export async function clearVideoPosition(youtubeId: string): Promise<void> {
  try {
    await deleteRecord('video-positions', youtubeId)
  } catch {
    /* storage unavailable */
  }
}
