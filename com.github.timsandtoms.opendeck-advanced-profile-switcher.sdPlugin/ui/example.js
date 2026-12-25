'use strict';
/*
 * Settings panel for the Example action. It only stores the key's settings:
 *   text   what the key shows ("" = the default text)
 */

let websocket = null;
let context = null;
let settings = {};

const text = document.getElementById('text');

function send(event, payload) {
  if (websocket && websocket.readyState === WebSocket.OPEN) websocket.send(JSON.stringify({ event, context, payload }));
}

function save() {
  settings.text = text.value;
  send('setSettings', settings);
}

// Called by OpenDeck when the panel opens.
// eslint-disable-next-line no-unused-vars
function connectElgatoStreamDeckSocket(inPort, inUUID, inRegisterEvent, inInfo, inActionInfo) {
  const actionInfo = JSON.parse(inActionInfo);
  context = actionInfo.context;
  settings = actionInfo.payload.settings || {};
  text.value = settings.text || '';

  websocket = new WebSocket('ws://127.0.0.1:' + inPort);
  websocket.onopen = () => websocket.send(JSON.stringify({ event: inRegisterEvent, uuid: inUUID }));
}

text.addEventListener('change', save);
