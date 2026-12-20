// Observe the synchronous click sent by Dioxus. Never store the event payload
// (which can include editor values) or send a replacement input.
export function observeImportEvent(client, element) {
  const requests = new Map();
  const stopRequest = client.on('Network.requestWillBeSent', ({requestId, request}) => {
    if (!request.url.endsWith('/__events')) return;
    const header = Object.keys(request.headers).find(key => key.toLowerCase() === 'dioxus-data');
    if (!header) return;
    let event;
    try {
      event = JSON.parse(Buffer.from(request.headers[header], 'base64').toString());
    } catch {
      return; // A missing matching event will fail the launch check.
    }
    if (event.name === 'click' && event.element === element) requests.set(requestId, null);
  });
  const stopResponse = client.on('Network.responseReceived', ({requestId, response}) => {
    if (requests.has(requestId)) requests.set(requestId, response.status);
  });
  return () => {
    stopRequest();
    stopResponse();
    return [...requests.values()];
  };
}
