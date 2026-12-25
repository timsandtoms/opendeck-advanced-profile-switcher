'use strict';
/*
 * Settings panel for Profile Step. The button's settings:
 *   direction  "next" or "previous"
 *   device     the ID of the device to switch ("" = the one the button is on)
 *   group      the ID of the group to go through ("" = automatic)
 * The groups themselves are shared by all buttons; groups.js takes care of them.
 */
(() => {
  const { panel, option } = window.aps;
  const $ = (id) => document.getElementById(id);
  const direction = $('direction'), device = $('device'), group = $('group');

  function render() {
    const settings = panel.settings;
    const chosen = settings.device || '';
    const target = chosen || panel.ownDevice;
    direction.value = settings.direction === 'previous' ? 'previous' : 'next';

    const others = panel.devices.map((d) => d.id).filter((id) => id !== panel.ownDevice);
    if (chosen && !others.includes(chosen)) others.push(chosen);
    device.replaceChildren(
      option('', 'This device (' + panel.deviceName(panel.ownDevice) + ')'),
      ...others.map((id) => option(id, panel.deviceName(id))),
    );
    device.value = chosen;

    const groups = panel.groups.filter((g) => g.device === target);
    group.replaceChildren(option('', 'Automatic'), ...groups.map((g) => option(g.id, g.name)));
    const missing = settings.group && !groups.some((g) => g.id === settings.group);
    if (missing) group.append(option(settings.group, 'Deleted group'));
    group.value = settings.group || '';

    if (missing) $('group-hint').textContent = 'This group was deleted. Choose another one.';
    else if (!groups.length) $('group-hint').textContent = 'This device has no groups yet. Make one below.';
    else if (!settings.group) $('group-hint').textContent = 'Uses the group that the device\'s current profile is in. If that is several groups or none, it uses the one you used last.';
    else $('group-hint').textContent = '';
  }

  direction.addEventListener('change', () => panel.saveSettings({ direction: direction.value }));
  // Groups belong to one device, so a group of the old device can't stay chosen.
  device.addEventListener('change', () => panel.saveSettings({ device: device.value === panel.ownDevice ? '' : device.value, group: '' }));
  group.addEventListener('change', () => panel.saveSettings({ group: group.value }));

  panel.start(render, () => panel.settings.device || panel.ownDevice);
})();
