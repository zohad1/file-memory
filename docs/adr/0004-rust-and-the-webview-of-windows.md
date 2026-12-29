# 4. Rust, and the web view that Windows has already

## The question

The program runs all day in the background, needs a good window, and people should be able to try it on a website. What is it built with?

## Compared

| Way | For | Against |
| --- | --- | --- |
| Electron | Known, and the same pages work on a website | Over 100 MB to download, and a whole browser runs all day |
| .NET with WPF | Made for Windows | The window cannot be tried on a website, and the engine would exist twice |
| Rust with a native toolkit | Small | Text from right to left and screen readers are weak in many of them, and again two sets of pages |
| Tauri | Small, web pages, well tested | An installer and many parts that this program does not need |
| Rust with `wry` and `tao`, the two parts below Tauri | Small, web pages, and only what is needed | The sign next to the clock and single start are own work |

## Decided

Rust with `wry` and `tao`. The program is one file of 2.7 MB. When the window is closed, its page is really gone, and what stays needs 18 MB.

The engine has no code for Windows in it, so it also runs in a web page. That is why the website is not a film of the program but the program.
