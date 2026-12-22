self.addEventListener('install', (e) =>
  e.waitUntil(
    caches
      .open(CACHE)
      .then((c) => c.addAll(FILES))
      .then(() => self.skipWaiting()),
  ),
)

self.addEventListener('activate', (e) =>
  e.waitUntil(
    caches
      .keys()
      .then((keys) =>
        Promise.all(
          keys
            .filter((k) => k !== CACHE)
            .slice(0, -1)
            .map((k) => caches.delete(k)),
        ),
      )
      .then(() => self.clients.claim()),
  ),
)

async function answer(request) {
  const any = { ignoreSearch: true, ignoreVary: true }
  return (await caches.match(request, { ...any, cacheName: CACHE })) ?? (await caches.match(request, any)) ?? fetch(request)
}

self.addEventListener('fetch', (e) => {
  if (e.request.method === 'GET') e.respondWith(answer(e.request))
})
