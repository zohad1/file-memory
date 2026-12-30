# How it works

## Why a power cut cannot hurt it

A drive does not write in the order in which a program asks. It may keep a new name and lose the content, or write half of a file. Only after a *flush* is something really there. Many programs keep one list of all copies and write it again and again. If the power goes off in that moment, the list is broken, and with it everything.

This program never writes over anything:

1. It writes the new round to a draft with another name.
2. It asks the drive to really keep it, and waits.
3. It gives the draft its name.
4. It asks the drive again.

If the power goes off before step 3, there is a draft that nobody relied on, and it is removed at the next start. After it, the round is complete. The list of all copies is read from the files themselves.

The test pretends a drive that may lose, cut or fill with zeros anything that was not flushed. What it learned was safe has to be there after each of 12,000 cuts.

## Why a copy needs little room

A file is cut into pieces of 32 to 512 kB. The cuts depend on the content near them. If you put a word in at the beginning, the pieces after it stay the same and are known already.

## How it reads Word and Excel

A Word file is a zip archive with XML in it. The program opens it by itself, takes out the text of each paragraph or the value of each cell, and compares that. How something looks, such as bold or a new colour, is not compared: then it says "Only its form changed, not the text". The copy itself is always the complete file.

## How long copies stay

| Age | What stays |
| --- | --- |
| Up to 7 days | Every copy |
| Up to 60 days | The last one of each hour |
| Older | The last one of each day |
| Deleted files | One year |

The last copy of a file always stays, as does the last one before an alarm.

## The alarm

If at least 40 files change or go within ten minutes, and that is a quarter of all files or 400 of them, it warns you. A slow program is noticed, too, because the count goes on over ten minutes. "Bring all files back" makes each file as it was one moment before the first of these changes.

It cannot know who did it. If you change many photos at once, it asks you as well, and you say "That was me".

## What it cannot do

- **Protect itself from a program that looks for it.** What runs as you may delete the memory. A second place that is not plugged in is the answer to that.
- **Remember what was before it.** It starts with the files as they are on its first day.
- **Read files that are held closed.** Some programs, such as Outlook with its mail file, let nobody read while they run. It says which files these are and tries again.
- **Keep a whole computer.** It has no copies of Windows, programs or settings, and no folders named `AppData`, `node_modules` or `.git`. Files over 2 GB are left out.
- **Keep every single save.** Two saves within 1.5 seconds become one copy.
- **Hide anything.** The copies are not locked with a password. Who can read your drive can read them.
- **See files that are only in the cloud.** OneDrive shows them, but reading them would load them all.

## Not tested yet

- A real plug pulled out of a real computer. Drives that lie about a flush exist, and no program can see that.
- Months of use on somebody's own files.
- Windows 10. It should work there, if the WebView2 runtime is installed.
