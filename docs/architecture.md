# Architecture

```
crates/
  memory/    the engine: what a version is, how the store is written, compared, tidied and healed
  app/       the Windows program: real folders, the watcher, the window and the sign next to the clock
  demo/      the engine for a web page, on a pretended disk
apps/web/
  src/program/   the pages of the program
  src/site/      the website around them
  src/lib/       what both share, and the pretended computer
tools/
  restore.py     takes everything out of a store without the program
```

## Three ideas hold it together

**The engine does not know Windows.** It asks a `Disk` for seven things: list, size, read, write, flush, rename, remove. In the program that is a folder. In the tests and on the website it is a `PretendDisk`, whose power can go off after any step. So exactly the code that runs on your computer is the code that was cut off 12,000 times.

**One thread owns the store.** The `Keeper` gets tasks: a file changed, or the window asks something. It does one after another, so there is no lock around the store. While it saves many files, it answers questions between two of them.

**One set of pages.** The window of the program is a page in WebView2, and it asks `POST /api/recent`, `/api/file`, `/api/change`. No port is opened for that: the window passes the question to the program directly. On the website, the same pages get their answers from the engine as WebAssembly.

## How a change becomes a copy

1. Windows tells the watcher that a path changed. Names such as `~$letter.docx` and `*.tmp` are left out.
2. After 1.5 seconds without another change, the keeper looks at the file. If size and time are as before, nothing happens.
3. The file is read and cut into pieces. A piece whose BLAKE3 fingerprint is known is not saved again.
4. If size or time changed while it was read, the copy may be half old and half new, so it is thrown away and tried again.
5. The round is written as one new file: draft, flush, rename, flush.
6. If a second place is there, the new file goes to it.

Every hour, all files are looked at once more, because Windows does not promise to tell every change.

## The store

A folder with files such as `00000017-00000032.0.fmem`. The name says which rounds are in it. Each file has pieces, then a list as JSON with the pieces and events, then a footer with the fingerprint of the list. Sixteen neighbours are joined to one larger file, and the old ones go only when the new one is safe. [`tools/restore.py`](../tools/restore.py) is the shortest description of the format.

## Safety of the window

- The page may load nothing from outside and send nothing to outside (Content-Security-Policy), and it cannot go to another address.
- Files from the memory are never given to the page as a page, only as bytes.
- The program has no network code at all.
