// Test-only observation of the application's workspace response reader. Do not
// clone/consume the response or replace the promises returned to the application.
function installWorkspaceResponseProbe() {
  const records = [];
  const streams = new WeakMap(), readers = new WeakMap(), decoders = new WeakMap();
  const originalFetch = window.fetch;
  const originalGetReader = ReadableStream.prototype.getReader;
  const originalRead = ReadableStreamDefaultReader.prototype.read;
  const originalStreamCancel = ReadableStream.prototype.cancel;
  const originalReaderCancel = ReadableStreamDefaultReader.prototype.cancel;
  const fetch = function(input, init) {
    const url = typeof input === 'string' ? input : input.url;
    const method = init?.method || input.method;
    const watched = new URL(url, location.href).pathname === '/api/v1/workspace'
      && (method === 'PATCH' || method === 'PUT');
    let record;
    if (watched) {
      record = { id: records.length + 1, method, chunks: [], bytes: 0, done: false };
      decoders.set(record, new TextDecoder('utf-8', { ignoreBOM: true, fatal: true }));
      records.push(record);
      // Match the browser request by its complete payload, not by the order in
      // which DevTools happens to deliver events. Only the request is cloned.
      try {
        const body = init?.body;
        if (body !== undefined) {
          record.requestBody = typeof body === 'string' ? body : new TextDecoder().decode(body);
        } else {
          input.clone().text().then(text => { record.requestBody = text; },
            error => { record.requestBodyError = String(error); });
        }
      } catch (error) { record.requestBodyError = String(error); }
      const signal = init?.signal || input.signal;
      signal?.addEventListener('abort', () => {
        record.aborted = true;
        record.doneWhenAborted = record.done;
      }, { once: true });
    }
    const result = originalFetch.apply(this, arguments);
    if (record) {
      result.then(response => {
        record.status = response.status;
        if (response.body) streams.set(response.body, record);
      }, error => { record.fetchError = String(error); });
    }
    return result;
  };
  const getReader = function() {
    const reader = originalGetReader.apply(this, arguments);
    if (streams.has(this)) readers.set(reader, streams.get(this));
    return reader;
  };
  const read = function() {
    const result = originalRead.apply(this, arguments), record = readers.get(this);
    if (record) result.then(chunk => {
      const bytes = chunk.value?.length || 0;
      record.bytes += bytes;
      if (record.bytes > 64 * 1024) record.truncated = true;
      if (!record.truncated) {
        try {
          const text = decoders.get(record).decode(chunk.value, { stream: !chunk.done });
          record.chunks.push({ done: chunk.done, bytes, text });
        } catch (error) { record.readError = String(error); }
      }
      if (chunk.done) record.done = true;
    }, error => { record.readError = String(error); });
    return result;
  };
  // cancel() can resolve a pending read with done=true without receiving EOF.
  // Record the request synchronously, before that read settles, and keep an
  // early cancellation latched even if cancel() is called again after closure.
  const recordCancellation = record => {
    if (record && !record.done) record.cancelledBeforeEof = true;
  };
  const streamCancel = function() {
    recordCancellation(streams.get(this));
    return originalStreamCancel.apply(this, arguments);
  };
  const readerCancel = function() {
    recordCancellation(readers.get(this));
    return originalReaderCancel.apply(this, arguments);
  };
  window.fetch = fetch;
  ReadableStream.prototype.getReader = getReader;
  ReadableStreamDefaultReader.prototype.read = read;
  ReadableStream.prototype.cancel = streamCancel;
  ReadableStreamDefaultReader.prototype.cancel = readerCancel;
  window.__workspaceResponseProbe = { records, dispose() {
    if (window.fetch === fetch) window.fetch = originalFetch;
    if (ReadableStream.prototype.getReader === getReader) ReadableStream.prototype.getReader = originalGetReader;
    if (ReadableStreamDefaultReader.prototype.read === read) ReadableStreamDefaultReader.prototype.read = originalRead;
    if (ReadableStream.prototype.cancel === streamCancel) ReadableStream.prototype.cancel = originalStreamCancel;
    if (ReadableStreamDefaultReader.prototype.cancel === readerCancel) ReadableStreamDefaultReader.prototype.cancel = originalReaderCancel;
    delete window.__workspaceResponseProbe;
  } };
}

// Observe consumption to EOF. PUT returns a bool and PATCH returns the committed workspace.
function workspaceResponseCompleted(records, requestBody, expectedWorkspace) {
  if (typeof requestBody !== 'string') return false;
  const matches = records.filter(record => record.requestBody === requestBody);
  if (matches.length !== 1) return false;
  const record = matches[0];
  if (!(record.status >= 200 && record.status < 300) || record.done !== true
      || record.fetchError || record.readError || record.requestBodyError || record.truncated || record.cancelledBeforeEof
      || (record.aborted && record.doneWhenAborted !== true)) return false;
  try {
    const response = JSON.parse(record.chunks.map(chunk => chunk.text).join(''));
    if (record.method === 'PATCH') {
      return expectedWorkspace !== undefined && require('node:util').isDeepStrictEqual(response, expectedWorkspace);
    }
    return expectedWorkspace === undefined && typeof response === 'boolean';
  }
  catch { return false; }
}

module.exports = { installWorkspaceResponseProbe, workspaceResponseCompleted };
