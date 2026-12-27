# Window checklist (spec §3)

Checked 2026-12-27 by script (client rectangle of the main window compared with the controls window) on two 1920x1080 monitors.

| Item | Result |
|---|---|
| Move, resize smaller and larger | pass |
| Maximise and restore, on each monitor | pass |
| Minimise and restore from the taskbar | pass (controls hide and return) |
| Move between the two monitors | pass |
| Monitors with different scale factors | not tested |
| Alt+Tab away and back | not tested |
| Closing the controls window quits the app | pass |
| No second taskbar button | pass (controls window is owned) |
| Title bar looks active while the controls have the keyboard | pass (screenshot) |
| Full screen (double click, F, Escape) | pass on the primary monitor; second monitor not tested |
