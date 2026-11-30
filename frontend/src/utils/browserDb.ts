/**
 * The site's IndexedDB database (this browser only), through the `idb` wrapper. Every
 * store is declared here, in one place, because adding a store means bumping the version
 * for everyone who opens it.
 */
import { openDB, type DBSchema, type IDBPDatabase, type StoreNames } from 'idb'

interface GicReviewDb extends DBSchema {
  'review-scroll-positions': {
    key: number
    value: { reviewId: number; scrollY: number; savedAt: number }
    indexes: { savedAt: number }
  }
  'video-positions': {
    key: string
    value: { youtubeId: string; seconds: number; savedAt: number }
    indexes: { savedAt: number }
  }
  'finished-videos': {
    key: string
    value: { youtubeId: string; savedAt: number }
    indexes: { savedAt: number }
  }
}

type Store = StoreNames<GicReviewDb>
export type StoredValue<S extends Store> = GicReviewDb[S]['value']
type StoredKey<S extends Store> = GicReviewDb[S]['key']

let databasePromise: Promise<IDBPDatabase<GicReviewDb>> | undefined

function openDatabase(): Promise<IDBPDatabase<GicReviewDb>> {
  databasePromise ??= openDB<GicReviewDb>('gic-review', 3, {
    upgrade(database, oldVersion) {
      if (oldVersion < 1) {
        database
          .createObjectStore('review-scroll-positions', { keyPath: 'reviewId' })
          .createIndex('savedAt', 'savedAt')
      }
      if (oldVersion < 2) {
        database
          .createObjectStore('video-positions', { keyPath: 'youtubeId' })
          .createIndex('savedAt', 'savedAt')
      }
      if (oldVersion < 3) {
        database
          .createObjectStore('finished-videos', { keyPath: 'youtubeId' })
          .createIndex('savedAt', 'savedAt')
      }
    },
    // A newer version opened in another tab: close this one and reopen on next use.
    blocking() {
      void databasePromise?.then((database) => database.close())
      databasePromise = undefined
    },
    terminated() {
      databasePromise = undefined
    },
  }).catch((error: unknown) => {
    databasePromise = undefined
    throw error
  })
  return databasePromise
}

export async function getRecord<S extends Store>(
  store: S,
  key: StoredKey<S>,
): Promise<StoredValue<S> | undefined> {
  return (await openDatabase()).get(store, key)
}

/** The records for `keys` that exist, read in one transaction. */
export async function getRecords<S extends Store>(
  store: S,
  keys: StoredKey<S>[],
): Promise<StoredValue<S>[]> {
  const tx = (await openDatabase()).transaction(store, 'readonly')
  const found = await Promise.all(keys.map((key) => tx.store.get(key)))
  await tx.done
  return found.filter((record) => record !== undefined) as StoredValue<S>[]
}

/**
 * Saves `record` in a store that holds at most `max` records. A record with the same key
 * is replaced in place; a new one replaces the oldest (by `savedAt`) once the store is full.
 */
export async function putCapped<S extends Store>(
  store: S,
  record: StoredValue<S>,
  max: number,
): Promise<void> {
  const database = await openDatabase()
  const tx = database.transaction(store, 'readwrite')
  const key = record[tx.store.keyPath as keyof StoredValue<S>] as StoredKey<S>
  if ((await tx.store.getKey(key)) === undefined && (await tx.store.count()) >= max) {
    const oldest = await tx.store.index('savedAt').openCursor()
    await oldest?.delete()
  }
  await tx.store.put(record)
  await tx.done
}

export async function deleteRecord<S extends Store>(store: S, key: StoredKey<S>): Promise<void> {
  await (await openDatabase()).delete(store, key)
}
