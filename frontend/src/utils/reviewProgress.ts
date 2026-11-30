import { MAX_SAVED_RESULTS } from '@/config'
import { getRecord, putCapped } from '@/utils/browserDb'

interface ReviewScrollMessage {
  type: 'gic-review-scroll'
  scrollY: number
  final?: boolean
}

export function isReviewScrollMessage(value: unknown): value is ReviewScrollMessage {
  if (!value || typeof value !== 'object') return false
  const message = value as Partial<ReviewScrollMessage>
  return (
    message.type === 'gic-review-scroll' &&
    typeof message.scrollY === 'number' &&
    Number.isFinite(message.scrollY) &&
    message.scrollY >= 0
  )
}

export async function getReviewScrollPosition(reviewId: number): Promise<number> {
  const position = await getRecord('review-scroll-positions', reviewId)
  return position && Number.isFinite(position.scrollY) && position.scrollY >= 0
    ? position.scrollY
    : 0
}

export async function saveReviewScrollPosition(reviewId: number, scrollY: number): Promise<void> {
  await putCapped(
    'review-scroll-positions',
    { reviewId, scrollY, savedAt: Date.now() },
    MAX_SAVED_RESULTS,
  )
}
