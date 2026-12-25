'use strict';
/*
 * Shared by the plugin's settings panels: the connection to OpenDeck, and the "Groups" section
 * that makes and edits groups of profiles.
 *
 * Groups are saved in the plugin's global settings:
 *   groups: [{ id, name, device, profiles: ["Default", "Games/Chess", ...] }]
 * Renaming a field loses the groups people already made.
 */
window.aps = (() => {
  let websocket = null;
  let context = null;
  let global = {};
  let globalLoaded = false;
  let sent = null;            // the groups we just saved, until the plugin confirms them
  let onChange = () => {};
  let targetDevice = () => '';

  let editing = null;         // the ID of the group that is open
  let confirming = false;     // "Delete" was pressed once

  const panel = {
    settings: {}, ownDevice: '', devices: [], groups: [],
    deviceName(id) {
      const found = panel.devices.find((d) => d.id === id);
      if (!found || !found.name) return id;
      // Two devices of the same model have the same name.
      const twins = panel.devices.filter((d) => d.name === found.name).length > 1;
      return found.name + (twins ? ' ' + id : '');
    },
    saveSettings(changes) {
      Object.assign(panel.settings, changes);
      send('setSettings', panel.settings);
      render();
    },
    start(render_, targetDevice_) { onChange = render_; targetDevice = targetDevice_; },
  };

  // ------------------------------------------------------------- small helpers

  function element(tag, props, ...children) {
    const node = Object.assign(document.createElement(tag), props);
    node.append(...children);
    return node;
  }
  const option = (value, text) => element('option', { value, textContent: text });
  function button(text, label, onclick, props) {
    const node = element('button', { type: 'button', textContent: text, title: label, onclick, ...props });
    node.setAttribute('aria-label', label);
    return node;
  }

  // ------------------------------------------------------------- connection

  function send(event, payload) {
    if (websocket && websocket.readyState === WebSocket.OPEN) websocket.send(JSON.stringify({ event, context, payload }));
  }

  function askForDevices() { send('sendToPlugin', { event: 'getDevices' }); }

  function useGlobal(settings) {
    const text = JSON.stringify((settings && settings.groups) || []);
    if (sent !== null && text !== sent) return;   // an answer to an earlier change
    sent = null;
    global = settings || {};
    globalLoaded = true;
    panel.groups = JSON.parse(text).filter((g) => g && g.id && g.device).map((g) => ({ ...g, name: g.name || 'Group', profiles: g.profiles || [] }));
    render();
  }

  function saveGroups() {
    global = { ...global, groups: panel.groups };
    const text = sent = JSON.stringify(panel.groups);
    setTimeout(() => { if (sent === text) sent = null; }, 2000);
    send('setGlobalSettings', global);
    render();
  }

  // Called by OpenDeck when the panel opens.
  window.connectElgatoStreamDeckSocket = (inPort, inUUID, inRegisterEvent, inInfo, inActionInfo) => {
    const actionInfo = JSON.parse(inActionInfo);
    context = actionInfo.context;
    panel.ownDevice = actionInfo.device;
    panel.settings = actionInfo.payload.settings || {};
    render();

    websocket = new WebSocket('ws://127.0.0.1:' + inPort);
    websocket.onopen = () => {
      websocket.send(JSON.stringify({ event: inRegisterEvent, uuid: inUUID }));
      send('getGlobalSettings');
      askForDevices();
      // The plugin may still be starting.
      const retry = setInterval(() => {
        if (panel.devices.length && globalLoaded) return clearInterval(retry);
        document.getElementById('waiting').hidden = false;
        if (!globalLoaded) send('getGlobalSettings');
        askForDevices();
      }, 1500);
    };
    websocket.onmessage = ({ data }) => {
      const message = JSON.parse(data);
      const payload = message.payload || {};
      if (message.event === 'didReceiveGlobalSettings') useGlobal(payload.settings);
      else if (message.event === 'didReceiveSettings') { panel.settings = payload.settings || {}; render(); }
      else if (message.event === 'sendToPropertyInspector' && payload.event === 'globalSettings') useGlobal(payload.settings);
      else if (message.event === 'sendToPropertyInspector' && payload.event === 'devices') {
        if (JSON.stringify(panel.devices) === JSON.stringify(payload.devices)) return;
        panel.devices = payload.devices;
        render();
      }
    };
  };

  // Profiles may have been added or renamed since the panel was last used.
  document.documentElement.addEventListener('mouseenter', askForDevices);
  window.addEventListener('focus', askForDevices);

  // ------------------------------------------------------------- the Groups section

  function newGroup() {
    const device = targetDevice();
    const names = panel.groups.map((g) => g.name);
    let number = 1;
    while (names.includes('Group ' + number)) number++;
    const id = Array.from(crypto.getRandomValues(new Uint8Array(8)), (b) => b.toString(16).padStart(2, '0')).join('');
    panel.groups.push({ id, name: 'Group ' + number, device, profiles: [] });
    open(id);
    saveGroups();
    const name = document.getElementById('group-name');
    name.focus();
    name.select();
  }

  function open(id) { editing = id; confirming = false; }

  function move(group, index, by) {
    const [name] = group.profiles.splice(index, 1);
    group.profiles.splice(index + by, 0, name);
    saveGroups();
    // Stay on the same button, so that it can be pressed again.
    const row = document.querySelectorAll('.profiles li')[index + by];
    const buttons = [...row.querySelectorAll('button')];
    const same = buttons[by < 0 ? 0 : 1];
    (same.disabled ? buttons.find((b) => !b.disabled) : same).focus();
  }

  function editor(group) {
    const device = panel.devices.find((d) => d.id === group.device);
    const existing = device ? device.profiles : [];
    const unused = existing.filter((name) => !group.profiles.includes(name));

    const name = element('input', { type: 'text', id: 'group-name', value: group.name, spellcheck: false, maxLength: 60 });
    name.addEventListener('change', () => { group.name = name.value.trim() || group.name; saveGroups(); });

    const list = element('ol', { className: 'profiles' }, ...group.profiles.map((profile, i) => {
      const missing = device && !existing.includes(profile);
      return element('li', { className: missing ? 'missing' : '' },
        element('span', { className: 'name', textContent: profile, title: profile }),
        ...(missing ? [element('span', { className: 'tag', textContent: 'missing' })] : []),
        button('\u2191', 'Move ' + profile + ' up', () => move(group, i, -1), { disabled: i === 0 }),
        button('\u2193', 'Move ' + profile + ' down', () => move(group, i, 1), { disabled: i === group.profiles.length - 1 }),
        button('\u00d7', 'Remove ' + profile + ' from the group', () => { group.profiles.splice(i, 1); saveGroups(); }),
      );
    }));

    const add = element('select', { id: 'group-add', disabled: !unused.length },
      option('', unused.length ? 'Add a profile\u2026' : 'All profiles are in this group'),
      ...unused.map((profile) => option(profile, profile)));
    add.addEventListener('change', () => {
      group.profiles.push(add.value);
      saveGroups();
      document.getElementById('group-add').focus();
    });

    const hints = [];
    if (group.profiles.some((profile) => device && !existing.includes(profile))) {
      hints.push('Missing profiles were renamed or deleted in OpenDeck. They are skipped. Add the new name and remove the old one.');
    }
    if (group.profiles.some((profile) => profile.includes('.'))) {
      hints.push('A profile with a dot in its name can stop buttons from plugins working properly in that profile, because of how OpenDeck names buttons. Renaming it avoids that.');
    }

    return element('div', { className: 'editor' },
      element('label', { htmlFor: 'group-name', textContent: 'Name' }), name,
      element('span', { className: 'label', textContent: 'Profiles, in order' }),
      group.profiles.length ? list : element('p', { className: 'hint', textContent: 'No profiles yet.' }),
      add,
      ...hints.map((text) => element('p', { className: 'hint warn', textContent: text })),
      element('div', { className: 'row between' },
        button(confirming ? 'Really delete this group?' : 'Delete group', 'Delete this group', () => {
          if (!confirming) { confirming = true; render(); return; }
          panel.groups = panel.groups.filter((g) => g !== group);
          open(null);
          saveGroups();
        }, { className: 'link danger' }),
        button('Done', 'Close this group', () => { open(null); render(); }, { className: 'link' }),
      ),
    );
  }

  function renderGroups() {
    const device = targetDevice();
    const known = panel.devices.some((d) => d.id === device) && globalLoaded;
    const groups = panel.groups.filter((g) => g.device === device);
    document.getElementById('groups').replaceChildren(
      element('div', { className: 'row between' },
        element('h2', { textContent: 'Groups on ' + panel.deviceName(device) }),
        button('+ New group', 'Make a new group', newGroup, { className: 'link', disabled: !known }),
      ),
      ...groups.map((group) => element('div', { className: 'group' + (group.id === editing ? ' open' : '') },
        button(group.name + ' (' + group.profiles.length + ')', 'Edit ' + group.name,
          () => { open(group.id === editing ? null : group.id); render(); }, { className: 'group-title', ariaExpanded: String(group.id === editing) }),
        ...(group.id === editing ? [editor(group)] : []),
      )),
      ...(groups.length ? [] : [element('p', { className: 'hint', textContent: 'A group is an ordered list of profiles to step through. All buttons of this plugin share the groups.' })]),
    );
  }

  function render() {
    if (panel.devices.length && globalLoaded) document.getElementById('waiting').hidden = true;
    // Redrawing replaces the name box, so keep what is being typed in it.
    const typing = document.activeElement && document.activeElement.id === 'group-name' ? document.activeElement : null;
    onChange();
    renderGroups();
    const again = typing && document.getElementById('group-name');
    if (again) {
      again.value = typing.value;
      again.focus();
      again.setSelectionRange(typing.selectionStart, typing.selectionEnd);
    }
  }

  return { panel, option };
})();
