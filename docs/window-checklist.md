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

## Phase 2 (main page), checked 2026-12-27 by script with generated videos

| Item | Result |
|---|---|
| Main page fills the window: start, small (640x360), after full screen | pass (window under 9 sample points) |
| Main page stays visible with another program in front | pass |
| All player controls fit the smallest window | pass |
| Folder dialog opens | pass (choosing a folder in it not tested) |
| "แก้หมวด" opens Notepad | not tested |
| Real film folder, hundreds of files | not tested |

Do not take screenshots by making the window topmost while the app is in the background: it can leave the controls window
behind and give a black picture that the screen itself does not show.
