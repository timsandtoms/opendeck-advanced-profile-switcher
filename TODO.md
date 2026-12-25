# To-do

What is planned, and what still has to be tried. Things that are done are removed from this list.

## To build

- [ ] **Profile Picker**, one action for knobs and keys: scroll through a group, then press to switch. The highlight goes back to the current profile after 10 seconds. The time can be changed, and leaving it empty turns this off.
- [ ] A **Profile Step** setting that only moves the picker's highlight, so that two plain keys can do the scrolling.
- [ ] Final icons for the plugin and its category, and a picture for the [README](README.md).

## To try

- [ ] **macOS:** switch profiles while OpenDeck's window is closed. A switch goes through that window, and macOS can pause windows that are hidden.
- [ ] **macOS:** check that the plugin finds OpenDeck's program and can switch at all.
- [ ] **Linux:** the normal packages (`.deb` and `.rpm`).
- [ ] **Linux, Flatpak:** the plugin runs inside Flatpak's sandbox, so check that it can start OpenDeck's program from there.
- [ ] **Linux, AppImage:** OpenDeck's program is in a temporary folder, so check that starting it from there works.

## To ask

- [ ] Ask OpenDeck's developer whether plugins may switch profiles with `--process-message`, or whether `switchProfile` could be allowed for all plugins. [DEVELOPMENT.md](DEVELOPMENT.md#how-it-works-with-opendeck) explains how it works now.
