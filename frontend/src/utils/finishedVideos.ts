/** Videos the viewer marked as finished (this browser only, IndexedDB). */
import { MAX_FINISHED_VIDEOS } from '@/config'
import { deleteRecord, getRecords, putCapped } from '@/utils/browserDb'

/** Which of these YouTube ids are marked finished (none if storage is unavailable). */
export async function getFinishedVideos(youtubeIds: string[]): Promise<Set<string>> {
  try {
    const records = await getRecords('finished-videos', youtubeIds)
    return new Set(records.map((r) => r.youtubeId))
  } catch {
    return new Set()
  }
}

/**
 * Marks or unmarks a video. Marking again replaces the video's record (newer `savedAt`);
 * a new mark replaces the oldest one once the store holds MAX_FINISHED_VIDEOS.
 * Returns false if storage is unavailable.
 */
export async function setVideoFinished(youtubeId: string, finished: boolean): Promise<boolean> {
  try {
    if (finished) {
      await putCapped('finished-videos', { youtubeId, savedAt: Date.now() }, MAX_FINISHED_VIDEOS)
    } else {
      await deleteRecord('finished-videos', youtubeId)
    }
    return true
  } catch {
    return false
  }
}
