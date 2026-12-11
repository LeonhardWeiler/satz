import { useSyncExternalStore } from 'react'

export const NARROW = '(max-width: 999px)'
export const LIGHT = '(prefers-color-scheme: light)'
export const REDUCED_MOTION = '(prefers-reduced-motion: reduce)'

type Query = typeof NARROW | typeof LIGHT | typeof REDUCED_MOTION

const lists = new Map<Query, MediaQueryList>()
const list = (q: Query) => {
  let m = lists.get(q)
  if (!m) {
    m = matchMedia(q)
    lists.set(q, m)
  }
  return m
}

export const matches = (q: Query) => list(q).matches

export function onMedia(q: Query, f: () => void) {
  const m = list(q)
  m.addEventListener('change', f)
  return () => m.removeEventListener('change', f)
}

const subscribers = new Map<Query, (f: () => void) => () => void>()
const subscriber = (q: Query) => {
  let s = subscribers.get(q)
  if (!s) {
    s = (f) => onMedia(q, f)
    subscribers.set(q, s)
  }
  return s
}

export const useMedia = (q: Query) => useSyncExternalStore(subscriber(q), () => matches(q))
