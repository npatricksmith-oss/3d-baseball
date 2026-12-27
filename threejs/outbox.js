// Play reports that the launcher has not taken yet. The browser keeps them, so they are still
// there after the page or the browser is closed. The launcher uses the same address for each
// game, so the page of the next game finds them.
function open() {
  return new Promise((done, fail) => {
    const request = indexedDB.open('play-reports', 1)
    request.onupgradeneeded = () => request.result.createObjectStore('waiting', { keyPath: 'id' })
    request.onsuccess = () => done(request.result)
    request.onerror = () => fail(request.error)
  })
}

async function change(mode, work) {
  const db = await open()
  try {
    return await new Promise((done, fail) => {
      const step = db.transaction('waiting', mode)
      const request = work(step.objectStore('waiting'))
      step.oncomplete = () => done(request.result)
      step.onerror = step.onabort = () => fail(step.error)
    })
  } finally {
    db.close()
  }
}

export const browserOutbox = {
  keep: (report) => change('readwrite', (store) => store.put(report)),
  drop: (id) => change('readwrite', (store) => store.delete(id)),
  all: () => change('readonly', (store) => store.getAll()),
}
