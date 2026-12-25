# Advanced Profile Switcher

Put your OpenDeck profiles in groups, and step through them on this device or another one.

## Requirements

* OpenDeck on Windows (64-bit), macOS (Apple Silicon or Intel) or Linux (x64 or ARM64). Nothing else to install. The plugin is made for OpenDeck 2.14.3; older versions haven't been tried.

## Profile Step

Goes to the next or previous profile in a group. After the last profile it starts again at the first.

1. Drag **Advanced Profile Switcher → Profile Step** onto a key.
2. Click **+ New group**, give it a name, and add profiles in the order you want.
3. Copy the key into every profile of the group. OpenDeck only runs the buttons of the profile you're on. A key that switches a different device only has to be there once.

| Control | What it does |
| --- | --- |
| **Go to** | The next or the previous profile. |
| **Device to switch** | The device the key is on, or another one. |
| **Group** | **Automatic** uses the group that the device's current profile is in. If that is several groups or none, it uses the one you used last on that device. Or choose one group to always use. |

If the device is on a profile outside the group, the key continues from the last profile of the group you were on. For example, in a group A, B, C, D, E: go from C to some other profile, press "next", and you get D. If you haven't used the group yet, "next" goes to its first profile and "previous" to its last.

## Groups

The lower part of the panel shows the groups of the device you chose. All keys share them, so removing a key never removes a group.

| Control | What it does |
| --- | --- |
| **+ New group** | Makes a group for the chosen device. |
| A group's name | Opens or closes the group. |
| **Name** | The group's name. |
| **↑ ↓ ×** | Move a profile up or down, or take it out of the group. The profile itself stays in OpenDeck. |
| **Add a profile…** | Adds one of the device's profiles to the end. |
| **Delete group** | Click twice to delete the group. Its profiles stay in OpenDeck. |

* **missing** means that the profile was renamed or deleted in OpenDeck. It is skipped. Add the new name and remove the old one.
* Avoid dots in profile names, such as "v1.5". OpenDeck uses dots to separate parts of a button's ID, so a dot can stop the settings panels and pictures of plugin buttons working in that profile.

## Troubleshooting

* **The key shows an alert**: there is nothing to switch to. Check that the device has a group with at least two profiles that still exist.
* **Anything else**: check the plugin log in OpenDeck's `logs/plugins` folder (Windows `%appdata%\opendeck\logs\plugins\`).
