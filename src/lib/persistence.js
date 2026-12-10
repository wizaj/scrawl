export function formatStorageError(err) {
  if (!err) return 'Unknown storage error';
  if (typeof err === 'string') return err;
  if (typeof err === 'object') {
    const message = typeof err.message === 'string' ? err.message : null;
    const path = typeof err.path === 'string' ? err.path : null;
    if (message && path) return `${message} (${path})`;
    if (message) return message;
  }
  return String(err);
}

/**
 * Serialized, debounced autosave controller with explicit flush and retry support.
 * Guarantees writes never overlap out-of-order and errors are surfaced instead of swallowed.
 */
export function createSaveController({
  write,
  debounceMs = 500,
  onStateChange = () => {},
}) {
  let timer = null;
  let dirty = false;
  let inFlight = false;
  let latestContent = '';
  let lastSavedContent = null;
  let status = 'idle'; // 'idle' | 'pending' | 'saving' | 'saved' | 'error'
  let lastError = null;
  let activeRunPromise = null;

  function emit() {
    onStateChange({
      status,
      error: lastError,
      dirty,
      inFlight,
    });
  }

  function clearTimer() {
    if (timer !== null) {
      clearTimeout(timer);
      timer = null;
    }
  }

  function seed(content) {
    latestContent = content;
    lastSavedContent = content;
    dirty = false;
    lastError = null;
    status = 'idle';
    emit();
  }

  function schedule(content) {
    latestContent = content;
    dirty = true;
    lastError = null;
    if (!inFlight) {
      status = 'pending';
    }
    emit();

    clearTimer();
    timer = setTimeout(() => {
      timer = null;
      void runLoop();
    }, debounceMs);
  }

  async function runLoop() {
    if (activeRunPromise) {
      return activeRunPromise;
    }

    activeRunPromise = (async () => {
      while (dirty) {
        const snapshot = latestContent;
        inFlight = true;
        status = 'saving';
        lastError = null;
        emit();

        try {
          await write(snapshot);
          lastSavedContent = snapshot;
          inFlight = false;
          // If no newer edits arrived while writing, we are clean.
          if (latestContent === snapshot) {
            dirty = false;
            status = 'saved';
            lastError = null;
            emit();
            return { ok: true };
          }
          // Otherwise loop immediately to write the newer snapshot.
        } catch (err) {
          inFlight = false;
          dirty = true;
          status = 'error';
          lastError = formatStorageError(err);
          emit();
          return { ok: false, error: lastError };
        }
      }

      return { ok: true };
    })();

    try {
      return await activeRunPromise;
    } finally {
      activeRunPromise = null;
    }
  }

  async function flush() {
    clearTimer();
    if (!dirty && !activeRunPromise) {
      return { ok: true };
    }
    return runLoop();
  }

  async function retry() {
    clearTimer();
    if (!dirty && lastSavedContent !== latestContent) {
      dirty = true;
    }
    return runLoop();
  }

  function hasUnsavedChanges() {
    return dirty || inFlight || status === 'error';
  }

  function dispose() {
    clearTimer();
  }

  return {
    seed,
    schedule,
    flush,
    retry,
    hasUnsavedChanges,
    dispose,
  };
}
