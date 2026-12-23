# Social preview

The picture GitHub shows when somebody shares a link to this repository. It is 1280 by 640 pixels, the
size GitHub shows best.

| File | What it is |
|---|---|
| `social-preview.html` | The drawing. This is the file to edit. |
| `social-preview.png` | The picture made from it. |
| `prices-may.csv`, `prices-june.csv` | The two files on the picture. The answer beside them is what the program says about them, and `apps/cli/tests/preview.rs` fails when that is no longer true. |

GitHub does not read the picture from here. After a change, open the settings of the repository, find
**Social preview** and upload `social-preview.png` again.

To make the picture, open the drawing in a browser at 1280 by 640 pixels and save what it shows. The
fonts Inter and IBM Plex Mono have to be installed. Look at the result: nothing may touch an edge.
