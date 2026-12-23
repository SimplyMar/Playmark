# Release notes

## 1.6.0

### Changes since the 1.2.0 public release

- Preview the relative path of the Windows companion before you start. The running session displays its filename, process ID and elapsed time.
- Filter the catalog by **All games**, **Windows matches only** or **Manual registration**. The preview explains why a title may need manual registration.
- Match Windows executables using filenames, folder names and supported launch options. More specific folder rules take priority. Unresolved ties stay in the manual list.
- Give each bundled manual entry a distinct filename and repeatable folder. If a folder is already occupied, Playmark uses a fresh temporary directory and leaves the previous contents alone.
- Open registration instructions from the session preview. Playmark does not change Discord settings or send Rich Presence updates.

### Catalog

The bundled catalog contains 25,804 entries. Of those, 10,372 have Windows rules and 15,432 use the manual flow. The companion is a separate Playmark process. A catalog match cannot guarantee that Discord will display an activity.

The downloadable CSV identifies the 50 Windows rules gained since the 1.5 development build. Its comparison column refers to that build, while the previous public release was 1.2.0.
