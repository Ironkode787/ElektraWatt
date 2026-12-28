# The README's pictures

Every picture of the program in the repository's [README](../../../README.md) is made by the program from the sample
project `fixtures/sample/sample.ew`: the pages by `ew render`, the window by the offscreen renderer of `elektrawatt
--headless --visual`, from the scripts here (`<picture>.ewui`). `pictures.py` runs them on a copy of the sample, cuts
each to the part it shows and writes the PNG files into `docs/images/`; its tables name each picture's page or script
and the part it shows.

```sh
cargo build -p ew -p elektrawatt
python3 -I docs/images/src/pictures.py                      # every picture
python3 -I docs/images/src/pictures.py window-parts page-door   # some of them
```

Make them anew when the window or the sample changes, before a release, and look at each at the width the README
shows it (a picture of the window across the page, about 880 pixels; a picture in the two-column table, about 430).
The first picture has a second one in the dark theme (`window-schematic-dark`), which GitHub shows to a reader who
uses its dark theme.
