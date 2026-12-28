# Advanced Profile Switcher

Put your OpenDeck profiles in groups, and go through a group with "next" and "previous" buttons. A button can switch the device it's on, or any other device.

This plugin is still being built. The [to-do list](TODO.md) shows what is planned.

## Features

- **Groups of profiles**: make named, ordered lists of a device's profiles. A profile can be in several groups.
- **Profile Step**: a button that goes to the next or previous profile in a group, and starts again at the end. One identical button works in every profile, so you no longer need a different one in each.
- **Control other devices**: a button on one device can step through the profiles of another.

## Requirements

- OpenDeck. The plugin is made for version 2.14.3; older versions haven't been tried.
- Windows 10 or newer (64-bit), macOS 10.15 or newer (Apple Silicon or Intel), or Linux (x64 or ARM64). Nothing else to install: the plugin is a single small program.

## Install

Download `com.github.timsandtoms.opendeck-advanced-profile-switcher.sdPlugin.zip` from the [latest release](https://github.com/timsandtoms/opendeck-advanced-profile-switcher/releases/latest) and install it from OpenDeck's Plugins tab (**Install from file**).

See the [changelog](https://github.com/timsandtoms/opendeck-advanced-profile-switcher/blob/main/CHANGELOG.md) for what's new in each version.

## Getting started

1. Drag **Advanced Profile Switcher → Profile Step** onto a key.
2. In the key's panel, click **+ New group**, give it a name, and add profiles in the order you want.
3. Copy the key into every profile of the group. OpenDeck only runs the buttons of the profile you're on.
4. Press it to go to the next profile.

## Privacy

The plugin never goes online. It reads the names of your profiles and which one each device is on from OpenDeck's settings folder, and never changes those files. It remembers the last profile you used in each group in a small file of its own.

## Troubleshooting

- **The key shows an alert**: there is nothing to switch to. Check that the device has a group with at least two profiles that still exist.
- **Anything else**: check the plugin's log in OpenDeck's `logs/plugins` folder.

Full details on every control are in the [plugin guide](https://github.com/timsandtoms/opendeck-advanced-profile-switcher/blob/main/com.github.timsandtoms.opendeck-advanced-profile-switcher.sdPlugin/README.md).

## License

[MIT](https://github.com/timsandtoms/opendeck-advanced-profile-switcher/blob/main/LICENSE)

The licenses of the open-source libraries in the program are in [THIRD-PARTY-LICENSES.md](https://github.com/timsandtoms/opendeck-advanced-profile-switcher/blob/main/com.github.timsandtoms.opendeck-advanced-profile-switcher.sdPlugin/THIRD-PARTY-LICENSES.md).
